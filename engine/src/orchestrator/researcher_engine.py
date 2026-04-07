"""ResearcherEngine -- autonomous background loop for Investigation workspaces."""
import asyncio
import json
import logging
import time
import uuid
from collections.abc import AsyncGenerator
from enum import Enum
from typing import TYPE_CHECKING

from ..config import settings
from ..llm_client import acomplete
from .tools.scrape_url import ScrapeUrlInput, ScrapeUrlTool
from .tools.search_web import SearchWebInput, SearchWebTool

if TYPE_CHECKING:
    from ..repositories.kg_repo import KgRepository

logger = logging.getLogger(__name__)


class EngineState(str, Enum):
    ACTIVE = "active"
    PAUSED = "paused"
    COMPLETE = "complete"


class ResearcherEngine:
    """Autonomous research loop for a single Investigation workspace.

    NOT an LLM agent -- a state machine that orchestrates LLM calls and
    search tools in a continuous gap-filling loop.
    """

    def __init__(self, workspace_id: str, poll_interval: int = 300,
                 kg_repo: "KgRepository | None" = None, focus_id: str | None = None,
                 user_id: str = "anonymous"):
        self.workspace_id = workspace_id
        self.focus_id = focus_id or workspace_id
        self.user_id = user_id
        self.poll_interval = poll_interval  # seconds between cycles
        self.state = EngineState.ACTIVE
        self._task: asyncio.Task | None = None
        self._event_queue: asyncio.Queue[dict] = asyncio.Queue()
        self._kg_repo = kg_repo
        self._knowledge_graph: dict = {
            "claims": [], "evidence": [], "sources": [], "connections": []
        }
        self._working_model: dict = {
            "summary": "", "confidence": 0, "stability": "shifting", "gaps": []
        }
        self._cycle_count = 0
        # Promoted seed context
        self._initial_query: str | None = None
        self._initial_sources: list[str] = []
        # Tool instances
        self._search_tool = SearchWebTool()
        self._scrape_tool = ScrapeUrlTool()

    # ── Lifecycle ──

    def start(self, initial_kg: dict | None = None, initial_model: dict | None = None,
              initial_query: str | None = None, initial_sources: list[str] | None = None):
        """Start the autonomous loop as a background task.
        
        Args:
            initial_kg: Optional initial knowledge graph seed
            initial_model: Optional initial working model seed
            initial_query: Optional query/focus statement from promotion seed (per contract)
            initial_sources: Optional list of source URLs from promotion seed (per contract)
        """
        if initial_kg:
            self._knowledge_graph = initial_kg
        if initial_model:
            self._working_model = initial_model
        # Store promoted seed context for investigation initialization
        if initial_query:
            self._initial_query = initial_query
        if initial_sources:
            self._initial_sources = initial_sources
        # Schedule KG load from Postgres if repo available and no initial KG provided
        if self._kg_repo and not initial_kg:
            asyncio.create_task(self._load_kg_from_db())
        self.state = EngineState.ACTIVE
        self._task = asyncio.create_task(self._run_loop())
        logger.info("ResearcherEngine started for workspace %s", self.workspace_id)

    def pause(self):
        """Pause the loop (completes current cycle, then stops)."""
        self.state = EngineState.PAUSED
        self._emit("engine_paused", {"workspace_id": self.workspace_id})
        logger.info("ResearcherEngine paused for workspace %s", self.workspace_id)

    def resume(self):
        """Resume a paused engine."""
        if self.state == EngineState.PAUSED:
            self.state = EngineState.ACTIVE
            self._task = asyncio.create_task(self._run_loop())
            self._emit("engine_resumed", {"workspace_id": self.workspace_id})
            logger.info("ResearcherEngine resumed for workspace %s", self.workspace_id)

    def stop(self):
        """Stop and mark complete."""
        self.state = EngineState.COMPLETE
        if self._task and not self._task.done():
            self._task.cancel()
        # Flush final KG state to DB
        if self._kg_repo:
            asyncio.create_task(self._persist_kg_to_db())
        self._emit("engine_complete", {"workspace_id": self.workspace_id})
        logger.info("ResearcherEngine stopped for workspace %s", self.workspace_id)

    def update_kg(self, kg: dict):
        """Update the engine's copy of the knowledge graph (called when user adds research)."""
        self._knowledge_graph = kg

    # ── SSE stream ──

    async def stream_events(self) -> AsyncGenerator[str, None]:
        """Yield SSE events as they happen."""
        while self.state != EngineState.COMPLETE:
            try:
                event = await asyncio.wait_for(self._event_queue.get(), timeout=30)
                yield f"event: {event['event']}\ndata: {json.dumps(event['data'])}\n\n"
            except TimeoutError:
                # Send heartbeat to keep connection alive
                yield f"event: heartbeat\ndata: {json.dumps({'ts': time.time()})}\n\n"

    def _emit(self, event: str, data: dict):
        """Emit an event to the SSE stream."""
        try:
            self._event_queue.put_nowait({"event": event, "data": data})
        except asyncio.QueueFull:
            logger.warning("Event queue full, dropping event: %s", event)

    async def _load_kg_from_db(self):
        """Load existing KG from Postgres on startup."""
        if not self._kg_repo:
            return
        try:
            nodes = await self._kg_repo.load_nodes(self.focus_id)
            edges = await self._kg_repo.load_edges(self.focus_id)
            # Convert DB rows to in-memory format
            claims = [n for n in nodes if n.get("node_type") == "claim"]
            sources = [n for n in nodes if n.get("node_type") == "source"]
            evidence = [n for n in nodes if n.get("node_type") not in ("claim", "source")]
            self._knowledge_graph = {
                "claims": [{"id": c["id"], "text": c["label"], "confidence": c.get("confidence_score", 0.5), "evidence": []} for c in claims],
                "evidence": [{"id": e["id"], "text": e["label"]} for e in evidence],
                "sources": [{"id": s["id"], "title": s["label"], "url": s.get("display_name", "")} for s in sources],
                "connections": [{"from": e["from_node_id"], "to": e["to_node_id"], "type": e.get("relationship_type", "")} for e in edges],
            }
            logger.info("Loaded %d nodes, %d edges from DB for focus %s", len(nodes), len(edges), self.focus_id)
        except Exception as e:
            logger.error("Failed to load KG from DB: %s", e)

    async def _persist_kg_to_db(self):
        """Write new/changed KG data to Postgres after each cycle."""
        if not self._kg_repo:
            return
        try:
            cycle_id = self._cycle_count

            # Persist claims as nodes
            for claim in self._knowledge_graph.get("claims", []):
                await self._kg_repo.upsert_node(
                    id=claim.get("id", str(uuid.uuid4())),
                    focus_id=self.focus_id,
                    label=claim.get("text", ""),
                    node_type="claim",
                    confidence_score=claim.get("confidence", 0.5),
                    provenance_type="engine",
                    provenance_id=str(cycle_id),
                )

            # Persist sources as nodes
            for source in self._knowledge_graph.get("sources", []):
                await self._kg_repo.upsert_node(
                    id=source.get("id", str(uuid.uuid4())),
                    focus_id=self.focus_id,
                    label=source.get("title", ""),
                    node_type="source",
                    display_name=source.get("url", ""),
                    provenance_type="engine",
                    provenance_id=str(cycle_id),
                )

            # Persist connections as edges (using existing IDs from in-memory graph)
            for conn in self._knowledge_graph.get("connections", []):
                await self._kg_repo.upsert_edge(
                    id=conn.get("id", str(uuid.uuid4())),
                    focus_id=self.focus_id,
                    from_node_id=conn.get("from", ""),
                    to_node_id=conn.get("to", ""),
                    relationship_type=conn.get("type", "related"),
                    provenance_type="engine",
                    provenance_id=str(cycle_id),
                )

            # Log activity
            await self._kg_repo.log_activity(
                focus_id=self.focus_id,
                kind="cycle_complete",
                message=f"Cycle {cycle_id}: {len(self._knowledge_graph.get('claims', []))} claims, "
                        f"{len(self._knowledge_graph.get('sources', []))} sources",
                detail={"cycle": cycle_id, "working_model": self._working_model},
                cycle_id=cycle_id,
            )
        except Exception as e:
            logger.error("Failed to persist KG to DB: %s", e)

    # ── Main loop ──

    async def _run_loop(self):
        """The autonomous research loop."""
        while self.state == EngineState.ACTIVE:
            self._cycle_count += 1

            # Check if we've reached max cycles
            if hasattr(settings, 'researcher_max_cycles') and self._cycle_count >= settings.researcher_max_cycles:
                self.stop()
                self._emit("engine_complete", {
                    "workspace_id": self.workspace_id,
                    "reason": "max_cycles_reached",
                    "total_cycles": self._cycle_count,
                })
                break

            try:
                self._emit("cycle_start", {
                    "cycle": self._cycle_count,
                    "workspace_id": self.workspace_id,
                })

                # Step 1: Identify gaps
                gaps = await self._identify_gaps()
                if not gaps:
                    self._emit("no_gaps_found", {
                        "message": "Knowledge graph appears comprehensive. Waiting for changes.",
                    })
                    # If no gaps found, increase wait time
                    await asyncio.sleep(self.poll_interval * 2)
                    continue

                self._emit("gaps_identified", {
                    "count": len(gaps),
                    "gaps": gaps[:5],  # top 5 for SSE (don't flood)
                })

                # Step 2: Plan searches for top gaps
                search_plans = await self._plan_searches(gaps[:3])  # focus on top 3 gaps
                self._emit("searches_planned", {"count": len(search_plans)})

                # Step 3: Gather evidence
                new_evidence, new_sources = await self._gather_evidence(search_plans)
                self._emit("evidence_gathered", {
                    "evidence_count": len(new_evidence),
                    "source_count": len(new_sources),
                })

                # Step 3b: Auto-enrich KG via Cognee extraction
                if self.state == EngineState.ACTIVE and new_sources:
                    enrichment = await self._run_cognee_extraction(new_sources)
                    if enrichment["nodes_created"] > 0 or enrichment["edges_created"] > 0:
                        self._emit("kg_enriched", {
                            "nodes_created": enrichment["nodes_created"],
                            "edges_created": enrichment["edges_created"],
                            "entity_labels": enrichment["entity_labels"][:10],
                            "relationship_types": enrichment["relationship_types"][:10],
                            "cycle": self._cycle_count,
                        })

                # Step 4: Evaluate impact on existing claims
                updates = await self._evaluate_evidence(new_evidence, new_sources)
                self._emit("evaluation_complete", {
                    "claims_updated": len(updates.get("claim_updates", [])),
                    "new_connections": len(updates.get("new_connections", [])),
                })

                # Step 5: Update knowledge graph
                await self._apply_updates(new_evidence, new_sources, updates)
                self._emit("graph_updated", {
                    "total_claims": len(self._knowledge_graph["claims"]),
                    "total_evidence": len(self._knowledge_graph["evidence"]),
                    "total_sources": len(self._knowledge_graph["sources"]),
                    "working_model": self._working_model,
                })

                self._emit("cycle_complete", {
                    "cycle": self._cycle_count,
                    "next_cycle_in": self.poll_interval,
                })

            except Exception as e:
                logger.error("Researcher engine cycle %d failed: %s", self._cycle_count, e)
                self._emit("cycle_error", {
                    "cycle": self._cycle_count,
                    "error": str(e),
                })

            # Wait before next cycle
            if self.state == EngineState.ACTIVE:
                await asyncio.sleep(self.poll_interval)

    # ── Pipeline steps ──

    async def _identify_gaps(self) -> list[dict]:
        """Use LLM to identify gaps in the knowledge graph."""
        claims = self._knowledge_graph.get("claims", [])
        
        if not claims:
            # No claims yet - create initial gaps
            return [{
                "type": "initial_research",
                "claim_text": "No claims in knowledge graph yet - need to establish initial understanding",
                "priority": 10,
            }]

        gaps = []
        
        # 1. Low-confidence claims: Claims with confidence < 0.5 that need more evidence
        for claim in claims:
            confidence = claim.get("confidence", 0.5)
            if confidence < 0.5:
                gaps.append({
                    "type": "low_confidence",
                    "claim_id": claim.get("id", ""),
                    "claim_text": claim.get("text", ""),
                    "confidence": confidence,
                    "priority": int((0.5 - confidence) * 20),  # Higher priority for lower confidence
                })

        # 2. Uncontested claims: Claims with evidence only on one side (no counter-evidence searched)
        for claim in claims:
            has_supporting = any(e.get("verdict") == "supports" for e in claim.get("evidence", []))
            has_refuting = any(e.get("verdict") == "refutes" for e in claim.get("evidence", []))
            if has_supporting and not has_refuting:
                gaps.append({
                    "type": "uncontested",
                    "claim_id": claim.get("id", ""),
                    "claim_text": claim.get("text", ""),
                    "side": "supports_only",
                    "priority": 7,
                })
            elif has_refuting and not has_supporting:
                gaps.append({
                    "type": "uncontested",
                    "claim_id": claim.get("id", ""),
                    "claim_text": claim.get("text", ""),
                    "side": "refutes_only",
                    "priority": 7,
                })

        # 3. Single-source claims: Claims based on a single source
        for claim in claims:
            evidence = claim.get("evidence", [])
            source_ids = set()
            for e in evidence:
                if "source_id" in e:
                    source_ids.add(e["source_id"])
            if len(source_ids) == 1 and len(evidence) > 0:
                gaps.append({
                    "type": "single_source",
                    "claim_id": claim.get("id", ""),
                    "claim_text": claim.get("text", ""),
                    "source_id": list(source_ids)[0],
                    "priority": 6,
                })

        # 4. Stale sources: Sources older than threshold (30 days)
        sources = self._knowledge_graph.get("sources", [])
        cutoff_time = time.time() - (30 * 24 * 60 * 60)
        for source in sources:
            published_at = source.get("published_at", 0)
            if published_at > 0 and published_at < cutoff_time:
                gaps.append({
                    "type": "stale_source",
                    "source_id": source.get("id", ""),
                    "source_title": source.get("title", ""),
                    "priority": 4,
                })

        # Sort by priority (higher = more important)
        gaps.sort(key=lambda g: g.get("priority", 0), reverse=True)
        
        # Return top gaps
        return gaps[:settings.researcher_max_gaps_per_cycle]

    async def _plan_searches(self, gaps: list[dict]) -> list[dict]:
        """Plan search queries to fill identified gaps."""
        if not gaps:
            return []

        # Build prompt with gap information
        gap_descriptions = []
        for gap in gaps:
            gap_type = gap.get("type", "unknown")
            if gap_type == "low_confidence":
                gap_descriptions.append(
                    f"- Claim '{gap.get('claim_text', '')}' has low confidence ({gap.get('confidence', 0):.2f}). "
                    "Search for both supporting and disconfirming evidence."
                )
            elif gap_type == "uncontested":
                gap_descriptions.append(
                    f"- Claim '{gap.get('claim_text', '')}' has only {gap.get('side', 'one-sided')} evidence. "
                    "Search for evidence from the opposite perspective."
                )
            elif gap_type == "single_source":
                gap_descriptions.append(
                    f"- Claim '{gap.get('claim_text', '')}' is based on a single source. "
                    "Search for corroborating sources."
                )
            elif gap_type == "stale_source":
                gap_descriptions.append(
                    f"- Source '{gap.get('source_title', '')}' may be outdated. "
                    "Search for more recent information."
                )
            elif gap_type == "initial_research":
                gap_descriptions.append(
                    "- Initial research needed. The knowledge graph is empty."
                )

        # Use LLM to generate search queries
        prompt = f"""You are a research planning assistant. Based on the following gaps in the knowledge graph, 
generate 1-3 search queries to fill each gap.

Knowledge Graph Summary:
- Total claims: {len(self._knowledge_graph.get('claims', []))}
- Working model confidence: {self._working_model.get('confidence', 0):.2f}
- Working model stability: {self._working_model.get('stability', 'unknown')}

Gaps to address:
{chr(10).join(gap_descriptions)}

For each gap, generate search queries that would help fill that gap.
Return a JSON array of objects with this structure:
[{{"gap_id": 0, "gap_type": "...", "queries": ["query 1", "query 2"]}}]

Focus on queries that will find high-quality sources and evidence."""

        try:
            response = await acomplete(
                model=settings.fast_model,
                messages=[{"role": "user", "content": prompt}],
                response_format={"type": "json_object"},
                max_tokens=2000,
            )
            
            content = response.choices[0].message.content
            plans = json.loads(content)
            
            # Ensure it's a list
            if isinstance(plans, dict) and "plans" in plans:
                plans = plans["plans"]
            
            return plans if isinstance(plans, list) else []
            
        except Exception as e:
            logger.error("Failed to plan searches: %s", e)
            # Fallback: generate simple queries from gaps
            fallback_plans = []
            for i, gap in enumerate(gaps):
                claim_text = gap.get("claim_text", "")
                if claim_text:
                    fallback_plans.append({
                        "gap_id": i,
                        "gap_type": gap.get("type", "unknown"),
                        "queries": [claim_text],
                    })
            return fallback_plans

    async def _gather_evidence(self, search_plans: list[dict]) -> tuple[list, list]:
        """Execute searches and extract evidence."""
        all_evidence = []
        all_sources = []
        
        # Collect all queries to run in parallel
        queries_to_run = []
        for plan in search_plans:
            gap_type = plan.get("gap_type", "unknown")
            queries = plan.get("queries", [])
            for query in queries:
                queries_to_run.append({
                    "query": query,
                    "gap_type": gap_type,
                })

        # Run searches in parallel
        search_tasks = []
        for item in queries_to_run:
            search_tasks.append(self._search_tool.execute(SearchWebInput(
                query=item["query"],
                max_results=5,
            )))
        
        search_results = await asyncio.gather(*search_tasks, return_exceptions=True)
        
        # Process results
        for i, result in enumerate(search_results):
            if isinstance(result, Exception):
                logger.warning("Search failed: %s", result)
                continue
            
            query_item = queries_to_run[i]
            gap_type = query_item.get("gap_type", "unknown")
            
            for r in result.results:
                source_id = str(uuid.uuid4())
                source = {
                    "id": source_id,
                    "url": r.url,
                    "title": r.title,
                    "snippet": r.snippet,
                    "published_at": time.time(),
                    "retrieved_at": time.time(),
                }
                all_sources.append(source)
                
                evidence = {
                    "id": str(uuid.uuid4()),
                    "source_id": source_id,
                    "source_url": r.url,
                    "title": r.title,
                    "excerpt": r.snippet,
                    "verdict": "pending",  # Will be set during evaluation
                    "gap_type": gap_type,
                    "query": query_item["query"],
                }
                all_evidence.append(evidence)

        return all_evidence, all_sources

    async def _evaluate_evidence(self, evidence: list, sources: list) -> dict:
        """Evaluate how new evidence affects existing claims."""
        claims = self._knowledge_graph.get("claims", [])
        
        if not claims:
            # No existing claims - all evidence is new
            return {
                "claim_updates": [],
                "new_connections": [],
                "model_update": {
                    "confidence": 0.5,
                    "stability": "initial",
                    "gaps": ["Need to establish initial claims"],
                }
            }

        # Build prompt for LLM evaluation
        prompt = f"""You are an evidence evaluation assistant. Given new evidence and existing claims in the knowledge graph, 
determine how the evidence relates to each claim.

Existing Claims:
{json.dumps(claims[:10], indent=2)}

New Evidence:
{json.dumps(evidence[:10], indent=2)}

For each piece of new evidence, determine:
1. Which claim (if any) it relates to
2. Whether it supports or refutes the claim (or is neutral)
3. Any new connections between claims

Return a JSON object with:
{{
  "claim_updates": [
    {{"claim_id": "...", "new_confidence": 0.7, "new_verdict": "confirmed"}}
  ],
  "new_connections": [
    {{"from": "claim_id_1", "to": "claim_id_2", "type": "supports"}}
  ],
  "model_update": {{
    "confidence": 0.65,
    "stability": "stabilizing",
    "gaps": ["remaining gaps"]
  }}
}}

If evidence doesn't relate to any existing claim, mark it as "new_claim" in claim_updates."""

        try:
            response = await acomplete(
                model=settings.strong_model,
                messages=[{"role": "user", "content": prompt}],
                response_format={"type": "json_object"},
                max_tokens=3000,
            )
            
            content = response.choices[0].message.content
            updates = json.loads(content)
            return updates
            
        except Exception as e:
            logger.error("Failed to evaluate evidence: %s", e)
            # Fallback: mark all evidence as pending
            return {
                "claim_updates": [],
                "new_connections": [],
                "model_update": {
                    "confidence": self._working_model.get("confidence", 0.5),
                    "stability": self._working_model.get("stability", "shifting"),
                    "gaps": ["Evaluation pending"],
                }
            }

    async def _apply_updates(self, evidence: list, sources: list, updates: dict):
        """Apply updates to the internal knowledge graph and working model."""
        # Add new sources
        existing_sources = self._knowledge_graph.get("sources", [])
        source_ids = {s.get("id") for s in existing_sources}
        for source in sources:
            if source.get("id") not in source_ids:
                existing_sources.append(source)
        self._knowledge_graph["sources"] = existing_sources

        # Add new evidence
        existing_evidence = self._knowledge_graph.get("evidence", [])
        evidence_ids = {e.get("id") for e in existing_evidence}
        for ev in evidence:
            if ev.get("id") not in evidence_ids:
                existing_evidence.append(ev)
        self._knowledge_graph["evidence"] = existing_evidence

        # Update claim confidence based on evaluation
        claim_updates = updates.get("claim_updates", [])
        claims = self._knowledge_graph.get("claims", [])
        
        for update in claim_updates:
            claim_id = update.get("claim_id")
            new_confidence = update.get("new_confidence")
            new_verdict = update.get("new_verdict")
            
            for claim in claims:
                if claim.get("id") == claim_id:
                    if new_confidence is not None:
                        claim["confidence"] = new_confidence
                    # Add evidence reference
                    if new_verdict and new_verdict != "pending":
                        for ev in evidence:
                            if ev.get("id") not in claim.get("evidence_ids", []):
                                claim.setdefault("evidence_ids", []).append(ev.get("id"))
                                claim.setdefault("evidence", []).append({
                                    "id": ev.get("id"),
                                    "verdict": new_verdict,
                                })
        
        self._knowledge_graph["claims"] = claims

        # Add new connections
        new_connections = updates.get("new_connections", [])
        existing_connections = self._knowledge_graph.get("connections", [])
        for conn in new_connections:
            if conn not in existing_connections:
                existing_connections.append(conn)
        self._knowledge_graph["connections"] = existing_connections

        # Update working model
        model_update = updates.get("model_update", {})
        if model_update:
            self._working_model["confidence"] = model_update.get("confidence", self._working_model.get("confidence", 0.5))
            self._working_model["stability"] = model_update.get("stability", self._working_model.get("stability", "shifting"))
            self._working_model["gaps"] = model_update.get("gaps", [])
            
            # Generate summary if not present
            if not self._working_model.get("summary"):
                await self._update_working_model_summary()

        # Persist to Postgres
        await self._persist_kg_to_db()

    async def _update_working_model_summary(self):
        """Update the working model summary using LLM."""
        claims = self._knowledge_graph.get("claims", [])

        if not claims:
            return

        prompt = f"""Summarize the current state of the investigation based on these claims:

{json.dumps([{"text": c.get("text", ""), "confidence": c.get("confidence", 0)} for c in claims[:10]], indent=2)}

Provide a brief (2-3 sentence) summary of what is known and the overall confidence level."""

        try:
            response = await acomplete(
                model=settings.fast_model,
                messages=[{"role": "user", "content": prompt}],
                max_tokens=500,
            )

            self._working_model["summary"] = response.choices[0].message.content
        except Exception as e:
            logger.error("Failed to update summary: %s", e)
            self._working_model["summary"] = f"Investigation in progress. {len(claims)} claims identified."

    # ── Cognee auto-enrichment ──

    async def _run_cognee_extraction(self, sources: list[dict]) -> dict:
        """Feed discovered source content through Cognee to extract entities and
        relationships, then write them back to the focus KG in Postgres.

        This is the core auto-enrichment loop: web content -> Cognee cognify ->
        extracted graph triplets -> KG nodes + edges with provenance_type='engine'.

        Args:
            sources: List of source dicts from _gather_evidence, each with
                     url, title, snippet keys.

        Returns:
            Summary dict with nodes_created, edges_created, entity_labels,
            relationship_types counts.
        """
        from ..knowledge.engine import add_content, cognify, get_extracted_graph

        result = {
            "nodes_created": 0,
            "edges_created": 0,
            "entity_labels": [],
            "relationship_types": [],
        }

        if not sources:
            return result

        # Dataset scoped to this investigation focus
        dataset_name = f"investigation-{self.focus_id}"

        # Step 1: Scrape full article text for top sources (limit to avoid
        # overwhelming Cognee in a single cycle)
        max_scrape = 5
        content_chunks: list[str] = []

        scrape_tasks = []
        scrape_sources: list[dict] = []
        for source in sources[:max_scrape]:
            url = source.get("url", "")
            if not url:
                continue
            scrape_tasks.append(
                self._scrape_tool.execute(ScrapeUrlInput(url=url))
            )
            scrape_sources.append(source)

        if scrape_tasks:
            scrape_results = await asyncio.gather(*scrape_tasks, return_exceptions=True)
            for i, scrape_result in enumerate(scrape_results):
                if isinstance(scrape_result, Exception):
                    src_url = scrape_sources[i].get("url")
                    logger.warning("Scrape failed for %s: %s", src_url, scrape_result)
                    continue
                if scrape_result.success and scrape_result.text:
                    # Limit content size to avoid Cognee overload
                    text = scrape_result.text[:10000]
                    content_chunks.append(
                        f"Source: {scrape_result.title}\nURL: {scrape_result.url}\n\n{text}"
                    )

        # Fall back to snippets if scraping yielded nothing
        if not content_chunks:
            for source in sources[:max_scrape]:
                snippet = source.get("snippet", "")
                title = source.get("title", "")
                url = source.get("url", "")
                if snippet:
                    content_chunks.append(f"Source: {title}\nURL: {url}\n\n{snippet}")

        if not content_chunks:
            logger.info("No content to feed to Cognee for focus %s", self.focus_id)
            return result

        # Step 2: Feed content into Cognee
        try:
            combined_content = "\n\n---\n\n".join(content_chunks)
            await add_content(
                combined_content,
                user_id=self.user_id,
                dataset_name=dataset_name,
            )
            await cognify(user_id=self.user_id, dataset_name=dataset_name)
            logger.info(
                "Cognee processing complete for focus %s (%d content chunks)",
                self.focus_id, len(content_chunks),
            )
        except Exception as e:
            logger.error("Cognee add/cognify failed for focus %s: %s", self.focus_id, e)
            # Log activity even on failure
            if self._kg_repo:
                await self._kg_repo.log_activity(
                    focus_id=self.focus_id,
                    kind="enrichment_failed",
                    message=f"Cognee extraction failed: {e}",
                    detail={"error": str(e), "source_count": len(sources)},
                    cycle_id=self._cycle_count,
                )
            return result

        # Step 3: Extract the graph triplets from Cognee/FalkorDB
        try:
            triplets = await get_extracted_graph(
                user_id=self.user_id,
                dataset_name=dataset_name,
            )
        except Exception as e:
            logger.error("get_extracted_graph failed for focus %s: %s", self.focus_id, e)
            return result

        if not triplets:
            logger.info("No triplets extracted by Cognee for focus %s", self.focus_id)
            return result

        # Step 4: Write extracted entities and relationships to the focus KG
        if not self._kg_repo:
            logger.warning(
                "No kg_repo -- cannot persist Cognee enrichment for focus %s",
                self.focus_id,
            )
            return result

        # Build a map of entity label -> node_id to avoid duplicates and to
        # link edges correctly
        entity_node_ids: dict[str, str] = {}
        relationship_types_seen: set[str] = set()

        for triplet in triplets:
            subject = triplet.get("subject", "")
            subject_type = triplet.get("subject_type", "entity")
            obj = triplet.get("object", "")
            obj_type = triplet.get("object_type", "entity")
            predicate = triplet.get("predicate", "related")
            confidence = triplet.get("confidence", 0.5)

            if not subject or not obj:
                continue

            # Upsert subject node
            if subject not in entity_node_ids:
                node_id = f"kgn_{int(time.time())}_{uuid.uuid4().hex[:6]}"
                try:
                    await self._kg_repo.upsert_node(
                        id=node_id,
                        focus_id=self.focus_id,
                        label=subject,
                        node_type=subject_type,
                        confidence_score=confidence,
                        provenance_type="engine",
                        provenance_id=f"cognee-cycle-{self._cycle_count}",
                        metadata={"source": "cognee_extraction", "cycle": self._cycle_count},
                    )
                    entity_node_ids[subject] = node_id
                    result["nodes_created"] += 1
                    result["entity_labels"].append(subject)
                except Exception as e:
                    logger.warning("Failed to upsert subject node '%s': %s", subject, e)
                    continue

            # Upsert object node
            if obj not in entity_node_ids:
                node_id = f"kgn_{int(time.time())}_{uuid.uuid4().hex[:6]}"
                try:
                    await self._kg_repo.upsert_node(
                        id=node_id,
                        focus_id=self.focus_id,
                        label=obj,
                        node_type=obj_type,
                        confidence_score=confidence,
                        provenance_type="engine",
                        provenance_id=f"cognee-cycle-{self._cycle_count}",
                        metadata={"source": "cognee_extraction", "cycle": self._cycle_count},
                    )
                    entity_node_ids[obj] = node_id
                    result["nodes_created"] += 1
                    result["entity_labels"].append(obj)
                except Exception as e:
                    logger.warning("Failed to upsert object node '%s': %s", obj, e)
                    continue

            # Create edge between subject and object
            from_id = entity_node_ids.get(subject)
            to_id = entity_node_ids.get(obj)
            if from_id and to_id:
                edge_id = f"kge_{int(time.time())}_{uuid.uuid4().hex[:6]}"
                try:
                    await self._kg_repo.upsert_edge(
                        id=edge_id,
                        focus_id=self.focus_id,
                        from_node_id=from_id,
                        to_node_id=to_id,
                        relationship_type=predicate,
                        confidence_score=confidence,
                        provenance_type="engine",
                        provenance_id=f"cognee-cycle-{self._cycle_count}",
                    )
                    result["edges_created"] += 1
                    relationship_types_seen.add(predicate)
                except Exception as e:
                    logger.warning("Failed to upsert edge '%s'->'%s': %s", subject, obj, e)

        result["relationship_types"] = list(relationship_types_seen)

        # Step 5: Log activity for the frontend ActivityFeed
        await self._kg_repo.log_activity(
            focus_id=self.focus_id,
            kind="kg_auto_enriched",
            message=(
                f"Auto-enrichment cycle {self._cycle_count}: "
                f"added {result['nodes_created']} entities and "
                f"{result['edges_created']} relationships from "
                f"{len(content_chunks)} sources"
            ),
            detail={
                "cycle": self._cycle_count,
                "nodes_created": result["nodes_created"],
                "edges_created": result["edges_created"],
                "entity_labels": result["entity_labels"][:20],
                "relationship_types": result["relationship_types"][:20],
                "source_count": len(content_chunks),
            },
            cycle_id=self._cycle_count,
        )

        logger.info(
            "Cognee enrichment for focus %s cycle %d: %d nodes, %d edges",
            self.focus_id, self._cycle_count,
            result["nodes_created"], result["edges_created"],
        )

        return result
