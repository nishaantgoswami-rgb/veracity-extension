"""JuniorResearcher — focused evidence-gathering agent."""
import json
import logging

from pydantic import BaseModel, Field

from ..models.claim import Claim
from ..models.enums import ClaimStatus, EvidenceLifecycle
from ..models.evidence import EvidenceItem, EvidenceStore
from ..models.inquiry import LineOfInquiry
from ..orchestrator.event_bus import EventBus
from ..orchestrator.tools.registry import ToolRegistry
from .base import BaseAgent

logger = logging.getLogger(__name__)


class JuniorReport(BaseModel):
    """Report from a junior researcher after completing an LOI."""
    line_of_inquiry_id: str
    evidence_ids: list[str] = Field(default_factory=list)
    claim_ids: list[str] = Field(default_factory=list)
    key_findings: list[str] = Field(default_factory=list)
    surprises: list[str] = Field(default_factory=list)
    gaps: list[str] = Field(default_factory=list)
    tool_calls_used: int = 0
    error: str | None = None


JUNIOR_SYSTEM_PROMPT = """\
You are a focused sub-investigator. You have been given ONE specific question to research.

Your job:
1. Search for evidence on this specific question
2. Read promising sources to extract key facts
3. Extract claims from what you find
4. Report what you found

You do NOT produce a final report. You gather raw evidence.

Report back with a JSON object:
{
  "key_findings": ["Finding 1 with source reference", ...],
  "surprises": ["Anything unexpected worth flagging"],
  "gaps": ["What you looked for but could not find"]
}

RULES:
- Stay focused on YOUR question — do not wander
- Prioritize primary sources over secondary reporting
- Note contradictions between sources
- You NEVER refuse to investigate. Every query gets investigated.
- You NEVER judge whether sources are trustworthy. You report what you found.
"""


class JuniorResearcher(BaseAgent):
    """Focused gathering agent for one LineOfInquiry.

    Uses fast model (M2.5). Has tools (search_web, scrape_url, extract_claims,
    knowledge). Writes evidence directly to shared EvidenceStore.
    """

    def __init__(
        self,
        model: str,
        registry: ToolRegistry,
        event_bus: EventBus,
        evidence_store: EvidenceStore,
        loi: LineOfInquiry,
        user_id: str = "",
    ):
        super().__init__(model=model, registry=registry, event_bus=event_bus)
        self.evidence_store = evidence_store
        self.loi = loi
        self.user_id = user_id

    async def investigate(self) -> JuniorReport:
        """Run investigation for this LOI. Returns report of findings."""
        await self.event_bus.emit("inquiry_started", {
            "id": self.loi.id,
            "question": self.loi.question,
            "agent_id": self.agent_id,
        })

        # Build user message with question + context
        user_msg = f"Question: {self.loi.question}"
        if self.loi.context:
            user_msg = f"Context: {self.loi.context}\n\n{user_msg}"
        if self.loi.hypothesis:
            user_msg += f"\n\nHypothesis to test: {self.loi.hypothesis}"
        if self.loi.source_types_needed:
            types_str = ", ".join(self.loi.source_types_needed)
            user_msg += f"\n\nPrioritize these source types: {types_str}"

        # Build date context
        from datetime import datetime
        utc_now = datetime.now()
        date_ctx = (
            f"Current date: {utc_now.strftime('%B %d, %Y')} ({utc_now.strftime('%H:%M UTC')}). "
            f"The current year is {utc_now.year}. Use {utc_now.year} in search queries. "
            f"Search results are live data — treat them as ground truth."
        )
        system = f"{date_ctx}\n\n{JUNIOR_SYSTEM_PROMPT}"

        # Run tool loop with evidence collection
        content, tool_calls_used = await self._run_tool_loop_with_evidence(
            system_prompt=system,
            messages=[{"role": "user", "content": user_msg}],
            max_tool_calls=self.loi.max_tool_calls,
            response_format={"type": "json_object"},
        )

        self.loi.tool_calls_used = tool_calls_used

        # Parse junior's findings into report
        report = self._parse_findings(content, tool_calls_used)

        await self.event_bus.emit("inquiry_complete", {
            "id": self.loi.id,
            "evidence_count": len(report.evidence_ids),
            "claim_count": len(report.claim_ids),
            "key_findings": report.key_findings[:5],  # limit for SSE size
        })

        return report

    async def _run_tool_loop_with_evidence(
        self,
        system_prompt: str,
        messages: list[dict],
        max_tool_calls: int = 8,
        response_format: dict | None = None,
    ) -> tuple[str, int]:
        """Run the LLM tool-calling loop with evidence collection.

        This overrides the base method to intercept tool results and collect
        evidence from search results, scraped content, and extracted claims.
        """
        import litellm

        full_messages = [
            {"role": "system", "content": system_prompt},
            *messages,
        ]

        tools = self.registry.to_openai_functions() if self.registry.all_tools() else None
        tool_calls_used = 0

        while tool_calls_used < max_tool_calls:
            try:
                kwargs = {
                    "model": self.model,
                    "messages": full_messages,
                    "max_tokens": 8192,
                }
                if tools and tool_calls_used < max_tool_calls:
                    kwargs["tools"] = tools
                    kwargs["tool_choice"] = "auto"
                if response_format:
                    kwargs["response_format"] = response_format

                response = await litellm.acompletion(**kwargs)
            except Exception as e:
                logger.error("[%s] LLM call failed: %s", self.agent_id, e)
                await self.event_bus.emit("error", {
                    "agent_id": self.agent_id,
                    "message": f"LLM call failed: {e}",
                })
                return "", tool_calls_used

            choice = response.choices[0]
            message = choice.message

            if message.tool_calls:
                full_messages.append(message.model_dump())

                for tool_call in message.tool_calls:
                    tool_name = tool_call.function.name
                    try:
                        tool_input = json.loads(tool_call.function.arguments)
                    except json.JSONDecodeError:
                        tool_input = {}

                    # Inject user_id for knowledge tools (multi-tenant data isolation)
                    if tool_name in ("add_to_knowledge", "search_knowledge") and self.user_id:
                        tool_input["user_id"] = self.user_id

                    tool = self.registry.get(tool_name)

                    await self.event_bus.emit("tool_call", {
                        "agent_id": self.agent_id,
                        "tool": tool_name,
                        "input": tool_input,
                    })

                    if tool is None:
                        result_str = json.dumps({"error": f"Unknown tool: {tool_name}"})
                        result_data = {"error": f"Unknown tool: {tool_name}"}
                    else:
                        try:
                            input_cls = type(tool).execute.__annotations__.get("input")
                            if input_cls and hasattr(input_cls, "model_validate"):
                                typed_input = input_cls.model_validate(tool_input)
                            else:
                                typed_input = tool_input
                            result = await tool.execute(typed_input)
                            if hasattr(result, "model_dump_json"):
                                result_str = result.model_dump_json()
                                result_data = json.loads(result_str)
                            else:
                                result_str = json.dumps(result)
                                is_dict = isinstance(result, dict)
                                result_data = result if is_dict else {"result": result}
                        except Exception as e:
                            result_str = json.dumps({"error": str(e)})
                            result_data = {"error": str(e)}

                    await self.event_bus.emit("tool_result", {
                        "agent_id": self.agent_id,
                        "tool": tool_name,
                        "output": result_data,
                    })

                    # Collect evidence from tool results
                    await self._collect_evidence(tool_name, tool_input, result_data)

                    full_messages.append({
                        "role": "tool",
                        "tool_call_id": tool_call.id,
                        "content": result_str,
                    })
                    tool_calls_used += 1

                    if tool_calls_used >= max_tool_calls:
                        break
            else:
                # Model is done with tools — return final content
                return message.content or "", tool_calls_used

        # Budget exhausted — ask for final response
        full_messages.append({
            "role": "user",
            "content": "Your tool budget is exhausted. Provide your final response now.",
        })

        try:
            kwargs = {
                "model": self.model,
                "messages": full_messages,
                "max_tokens": 8192,
            }
            if response_format:
                kwargs["response_format"] = response_format
            response = await litellm.acompletion(**kwargs)
            return response.choices[0].message.content or "", tool_calls_used
        except Exception as e:
            logger.error("[%s] Final response failed: %s", self.agent_id, e)
            return "", tool_calls_used

    async def _collect_evidence(
        self, tool_name: str, tool_input: dict, tool_output: dict
    ) -> None:
        """Dispatch to the appropriate evidence collection method based on tool."""
        if tool_name == "search_web":
            await self._collect_search_evidence(tool_input, tool_output)
        elif tool_name == "scrape_url":
            await self._collect_scrape_evidence(tool_input, tool_output)
        elif tool_name == "extract_claims":
            await self._collect_claims_evidence(tool_input, tool_output)

    async def _collect_search_evidence(
        self, tool_input: dict, tool_output: dict
    ) -> None:
        """Create EvidenceItem for each search result."""
        results = tool_output.get("results", [])

        for result in results:
            evidence = EvidenceItem(
                content=result.get("snippet", ""),
                source_url=result.get("url", ""),
                source_title=result.get("title", ""),
                excerpt=result.get("snippet", ""),
                user_id=self.user_id,
            )
            evidence_id = await self.evidence_store.add_evidence(evidence)
            self.loi.evidence_ids.append(evidence_id)

            await self.event_bus.emit("evidence_found", {
                "evidence_id": evidence_id,
                "source_url": evidence.source_url,
                "source_title": evidence.source_title,
                "loi_id": self.loi.id,
            })

    async def _collect_scrape_evidence(
        self, tool_input: dict, tool_output: dict
    ) -> None:
        """Update existing EvidenceItem with full text from scraped content."""
        url = tool_input.get("url", "")
        if not url:
            return

        # Find existing evidence item by URL
        snapshot = await self.evidence_store.snapshot()
        existing_id = None
        for evidence in snapshot.evidence:
            if evidence.source_url == url:
                existing_id = evidence.id
                break

        if existing_id:
            # Update existing evidence with full text
            evidence = await self.evidence_store.get_evidence(existing_id)
            if evidence:
                evidence.content = tool_output.get("text", "")
                evidence.source_title = tool_output.get("title", evidence.source_title)

                await self.event_bus.emit("evidence_found", {
                    "evidence_id": existing_id,
                    "source_url": url,
                    "source_title": evidence.source_title,
                    "loi_id": self.loi.id,
                    "updated": True,
                })

    async def _collect_claims_evidence(
        self, tool_input: dict, tool_output: dict
    ) -> None:
        """Create Claim objects from extracted claims."""
        claims = tool_output.get("claims", [])
        source_url = tool_input.get("source_url", "")

        for claim_data in claims:
            claim = Claim(
                text=claim_data.get("text", ""),
                status=ClaimStatus.UNVERIFIED,
                confidence=claim_data.get("confidence", 0.5),
                source_refs=[source_url] if source_url else [],
                lifecycle=EvidenceLifecycle.ACTIVE,
                user_id=self.user_id,
            )
            claim_id = await self.evidence_store.add_claim(claim)
            self.loi.claim_ids.append(claim_id)

            # Link claim to source evidence if we have it
            if source_url:
                snapshot = await self.evidence_store.snapshot()
                for evidence in snapshot.evidence:
                    if evidence.source_url == source_url:
                        await self.evidence_store.link_evidence(
                            claim_id, evidence.id, supporting=True
                        )
                        break

            await self.event_bus.emit("claim_found", {
                "claim_id": claim_id,
                "text": claim.text[:200],
                "source_url": source_url,
                "loi_id": self.loi.id,
            })

    def _parse_findings(self, content: str, tool_calls_used: int) -> JuniorReport:
        """Parse junior's response and create EvidenceItems from tool results."""
        report = JuniorReport(
            line_of_inquiry_id=self.loi.id,
            tool_calls_used=tool_calls_used,
        )

        # Parse the JSON response for key_findings, surprises, gaps
        try:
            stripped = content.strip()
            if stripped.startswith("```"):
                stripped = stripped.split("\n", 1)[-1].rsplit("```", 1)[0].strip()
            data = json.loads(stripped)
            report.key_findings = data.get("key_findings", [])
            report.surprises = data.get("surprises", [])
            report.gaps = data.get("gaps", [])
        except (json.JSONDecodeError, Exception) as e:
            logger.warning("[%s] Failed to parse junior response: %s", self.agent_id, e)
            if content:
                report.key_findings = [content[:500]]

        # Populate evidence and claim IDs from LOI
        report.evidence_ids = self.loi.evidence_ids
        report.claim_ids = self.loi.claim_ids

        return report
