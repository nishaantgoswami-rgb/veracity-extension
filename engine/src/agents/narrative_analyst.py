"""Narrative Analyst: detects framing differences across sources."""
import json

import litellm
from pydantic import BaseModel, Field

from ..config import settings
from ..knowledge.engine import search_knowledge


class FrameDetection(BaseModel):
    """A detected narrative frame across one or more sources."""
    label: str  # e.g., "Economic impact focus", "Security threat framing"
    emphasis: list[str]  # what this frame highlights
    omissions: list[str]  # what this frame leaves out
    source_urls: list[str]  # which sources use this frame
    language_patterns: list[str] = Field(default_factory=list)  # characteristic phrases


class OmissionPattern(BaseModel):
    """A fact or angle that some sources include but others omit."""
    description: str
    included_by: list[str]  # source URLs that include this
    omitted_by: list[str]  # source URLs that omit this


class NarrativeAnalystOutput(BaseModel):
    """Output of the Narrative Analyst."""
    frames: list[FrameDetection]
    omission_patterns: list[OmissionPattern]
    convergence_points: list[str]  # facts all sources agree on
    divergence_points: list[str]  # facts sources disagree on or frame differently
    source_groupings: dict[str, list[str]]  # group label -> source URLs


class NarrativeAnalyst:
    """Agent that detects framing differences across sources.

    This agent does NOT judge which frame is correct. It surfaces the structural
    differences in how sources present information.
    """

    def __init__(self):
        self.model = settings.llm_model

    async def analyze(
        self,
        sources: list[dict],
        query: str,
        dataset_name: str = "default",
        user_id: str = "default",
    ) -> NarrativeAnalystOutput:
        """Analyze narrative framing across sources.

        Args:
            sources: List of source dicts with url, title, text
            query: The original investigation query for context
            dataset_name: Cognee dataset for additional context
            user_id: User ID for multi-tenant data isolation
        """
        if len(sources) < 2:
            return NarrativeAnalystOutput(
                frames=[],
                omission_patterns=[],
                convergence_points=[],
                divergence_points=[],
                source_groupings={},
            )

        # Get additional context from knowledge graph
        kg_results = await search_knowledge(
            query,
            user_id=user_id,
            dataset_name=dataset_name,
        )

        # Prepare source content for analysis
        source_texts = []
        for i, s in enumerate(sources[:12]):  # limit to 12 for context window
            text = s.get("text", "")[:2000]  # truncate each source
            source_texts.append(
                f"[Source {i+1}] {s.get('title', 'Unknown')}\n"
                f"URL: {s.get('url', '')}\n"
                f"Type: {s.get('source_type', 'unknown')}\n"
                f"Text:\n{text}\n"
                f"---"
            )

        # Prepare knowledge graph context
        kg_context = ""
        if kg_results:
            kg_items = []
            for r in kg_results[:5]:
                if hasattr(r, "model_dump"):
                    kg_items.append(json.dumps(r.model_dump(), default=str)[:300])
                else:
                    kg_items.append(str(r)[:300])
            kg_context = "\n".join(kg_items)

        prompt = f"""Analyze the narrative framing across these sources about: "{query}"

{chr(10).join(source_texts)}

KNOWLEDGE GRAPH DATA (for context):
{kg_context or "(no additional data)"}

Analyze:

1. FRAMES: Identify distinct narrative frames. A frame is a pattern of
emphasis and omission - what the source highlights and what it leaves out.
Give each frame a descriptive label.

2. OMISSIONS: Identify facts or angles that some sources include but others
omit. This is NOT about one being "right" - it's about what each source chose
to present.

3. CONVERGENCE: What facts do all (or nearly all) sources agree on?

4. DIVERGENCE: Where do sources disagree or frame the same fact differently?

5. GROUPINGS: Group sources by which frame they primarily use.

Return a JSON object:
{{
  "frames": [
    {{
      "label": "descriptive frame label",
      "emphasis": ["what this frame highlights"],
      "omissions": ["what this frame leaves out"],
      "source_urls": ["urls of sources using this frame"],
      "language_patterns": ["characteristic phrases or word choices"]
    }}
  ],
  "omission_patterns": [
    {{
      "description": "fact or angle",
      "included_by": ["source urls"],
      "omitted_by": ["source urls"]
    }}
  ],
  "convergence_points": ["facts all sources agree on"],
  "divergence_points": ["facts sources frame differently"],
  "source_groupings": {{
    "Frame Label": ["source urls"]
  }}
}}

Return ONLY the JSON object. Be specific - reference actual content from
the sources."""

        try:
            response = await litellm.acompletion(
                model=self.model,
                messages=[
                    {"role": "system", "content": (
                        "You are a narrative analysis expert. You detect how different sources "
                        "frame the same story - what they emphasize, what they omit, what "
                        "language they use. You NEVER judge which frame is correct or more "
                        "truthful. You surface structural differences so the reader can see "
                        "the full picture."
                    )},
                    {"role": "user", "content": prompt},
                ],
                api_key=settings.llm_api_key,
                temperature=0.2,
            )

            content = response.choices[0].message.content or "{}"
            content = content.strip()
            if content.startswith("```"):
                content = content.split("\n", 1)[1] if "\n" in content else content[3:]
            if content.endswith("```"):
                content = content[:-3]
            content = content.strip()

            data = json.loads(content)

            frames = [
                FrameDetection(
                    label=f.get("label", ""),
                    emphasis=f.get("emphasis", []),
                    omissions=f.get("omissions", []),
                    source_urls=f.get("source_urls", []),
                    language_patterns=f.get("language_patterns", []),
                )
                for f in data.get("frames", [])
            ]

            omissions = [
                OmissionPattern(
                    description=o.get("description", ""),
                    included_by=o.get("included_by", []),
                    omitted_by=o.get("omitted_by", []),
                )
                for o in data.get("omission_patterns", [])
            ]

            return NarrativeAnalystOutput(
                frames=frames,
                omission_patterns=omissions,
                convergence_points=data.get("convergence_points", []),
                divergence_points=data.get("divergence_points", []),
                source_groupings=data.get("source_groupings", {}),
            )

        except Exception as e:
            return NarrativeAnalystOutput(
                frames=[],
                omission_patterns=[],
                convergence_points=[],
                divergence_points=[f"Analysis failed: {e}"],
                source_groupings={},
            )
