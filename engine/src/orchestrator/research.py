"""Research pipeline -- structured claim analysis with parallel evidence gathering."""
import asyncio
import json
import logging
import time
import uuid
from collections.abc import AsyncGenerator

from litellm import acompletion

from ..config import settings

logger = logging.getLogger(__name__)


async def run_research_pipeline(
    query: str,
    workspace_id: str | None = None,
    existing_claims: list[dict] | None = None,
    user_id: str = "anonymous",
    language: str = "en",
) -> AsyncGenerator[str, None]:
    """Run the research pipeline, yielding SSE events."""
    research_id = f"res_{int(time.time())}_{uuid.uuid4().hex[:6]}"
    existing_claims = existing_claims or []

    yield _sse("research_start", {"research_id": research_id, "query": query})

    # ── Step 1: Classify ──
    query_type, context = await _classify_query(query)
    yield _sse("query_classified", {"type": query_type, "context": context})

    # ── Step 2: Decompose into claims ──
    claims = await _decompose_claims(query, query_type)
    yield _sse("claims_identified", {
        "count": len(claims),
        "claims": [{"id": c["id"], "text": c["text"]} for c in claims],
    })

    # ── Step 3: Parallel evidence gathering ──
    evidence_tasks = []
    for claim in claims:
        evidence_tasks.append(_research_claim(claim, language))

    results = await asyncio.gather(*evidence_tasks, return_exceptions=True)

    all_evidence = []
    all_sources = []
    for i, result in enumerate(results):
        if isinstance(result, Exception):
            logger.error("Research failed for claim %s: %s", claims[i]["id"], result)
            continue

        claim_evidence, claim_sources = result
        all_evidence.extend(claim_evidence)
        all_sources.extend(claim_sources)

        yield _sse("evidence_found", {
            "claim_id": claims[i]["id"],
            "claim_text": claims[i]["text"],
            "evidence_for": [e for e in claim_evidence if claims[i]["id"] in e.get("supports", [])],
            "evidence_against": [e for e in claim_evidence if claims[i]["id"] in e.get("refutes", [])],
            "sources": claim_sources,
        })

    # ── Step 4: Cross-reference with existing KG ──
    cross_refs = []
    if existing_claims:
        cross_refs = await _cross_reference(claims, all_evidence, existing_claims)
        yield _sse("cross_reference", {"connections": cross_refs})

    # ── Step 5: Synthesize verdicts ──
    verdicts = await _synthesize_verdicts(claims, all_evidence, all_sources, cross_refs)
    yield _sse("verdicts", {"verdicts": verdicts})

    # ── Final: complete ──
    yield _sse("research_complete", {
        "research_id": research_id,
        "claims": verdicts,
        "evidence": all_evidence,
        "sources": all_sources,
        "connections": cross_refs,
    })


def _sse(event: str, data: dict) -> str:
    return f"event: {event}\ndata: {json.dumps(data)}\n\n"


# ── Pipeline step implementations ──

CLASSIFY_PROMPT = """You are Veracity, a fact-checking research assistant.
Classify the user's query into one of these categories:
- factual: verifiable fact claim
- comparative: comparing two things
- causal: cause-effect relationship
- predictive: about future outcomes
- opinion: subjective (still researchable)
- complex: multi-part, needs decomposition

Return a JSON object with:
- "type": the category
- "context": brief summary of what's being asked

Query: {query}

Respond with JSON only."""


async def _classify_query(query: str) -> tuple[str, str]:
    """Classify the query type using FAST_MODEL."""
    try:
        response = await acompletion(
            model=settings.fast_model,
            messages=[
                {"role": "system", "content": CLASSIFY_PROMPT.format(query=query)},
                {"role": "user", "content": query},
            ],
            response_format={"type": "json_object"},
            temperature=0.3,
        )
        content = response.choices[0].message.content
        data = json.loads(content)
        return data.get("type", "factual"), data.get("context", "")
    except Exception as e:
        logger.warning("Classification failed: %s, defaulting to factual", e)
        return "factual", ""


DECOMPOSE_PROMPT = """You are Veracity, a fact-checking research assistant.
Break down the user's query into 2-4 individually checkable claims.

Requirements for each claim:
- Specific and falsifiable
- Independent (can be checked without the others)
- Collectively covering the original query

Return a JSON array of claim objects with:
- "id": unique identifier (e.g., "claim_1")
- "text": the claim text
- "search_queries": 1-2 search queries to find evidence

Original query: {query}
Query type: {query_type}

Respond with JSON array only."""


async def _decompose_claims(query: str, query_type: str) -> list[dict]:
    """Decompose query into claims using STRONG_MODEL."""
    try:
        response = await acompletion(
            model=settings.strong_model,
            messages=[
                {"role": "system", "content": DECOMPOSE_PROMPT.format(query=query, query_type=query_type)},
                {"role": "user", "content": query},
            ],
            response_format={"type": "json_object"},
            temperature=0.4,
        )
        content = response.choices[0].message.content
        claims = json.loads(content)
        
        # Ensure it's a list
        if isinstance(claims, dict) and "claims" in claims:
            claims = claims["claims"]
        elif not isinstance(claims, list):
            claims = [claims]
        
        # Add unique IDs if missing
        for i, claim in enumerate(claims):
            if "id" not in claim:
                claim["id"] = f"claim_{i+1}"
        
        return claims[:4]  # Limit to 4 claims
        
    except Exception as e:
        logger.error("Claim decomposition failed: %s", e)
        # Return a single fallback claim
        return [{"id": "claim_1", "text": query, "search_queries": [query]}]


async def _research_claim(claim: dict, language: str) -> tuple[list, list]:
    """Research a single claim: search for and against, evaluate sources."""
    from ..orchestrator.tools.search_web import SearchWebInput, SearchWebTool
    
    search_lang = language.split("-")[0] if language else "en"
    search_tool = SearchWebTool(language=search_lang)
    
    claim_id = claim["id"]
    claim_text = claim["text"]
    search_queries = claim.get("search_queries", [claim_text])
    
    evidence_list = []
    source_list = []
    
    # Search FOR the claim (supporting evidence)
    supporting_queries = search_queries[:2]
    for sq in supporting_queries:
        try:
            result = await search_tool.execute(SearchWebInput(query=sq, max_results=3))
            for r in result.results:
                source_id = f"src_{uuid.uuid4().hex[:8]}"
                source_list.append({
                    "id": source_id,
                    "url": r.url,
                    "title": r.title,
                    "snippet": r.snippet,
                    "domain": _extract_domain(r.url),
                })
                evidence_list.append({
                    "id": f"ev_{uuid.uuid4().hex[:8]}",
                    "text": r.snippet,
                    "sourceId": source_id,
                    "supports": [claim_id],
                    "refutes": [],
                    "confidence": 0.7,  # Default confidence
                })
        except Exception as e:
            logger.warning("Search failed for %s: %s", sq, e)
    
    # Search AGAINST the claim (contradicting evidence)
    negation_queries = [f"not: {sq}" for sq in search_queries[:1]]
    negation_queries.append(f"{claim_text} false")
    for nq in negation_queries[:2]:
        try:
            result = await search_tool.execute(SearchWebInput(query=nq, max_results=2))
            for r in result.results:
                source_id = f"src_{uuid.uuid4().hex[:8]}"
                source_list.append({
                    "id": source_id,
                    "url": r.url,
                    "title": r.title,
                    "snippet": r.snippet,
                    "domain": _extract_domain(r.url),
                })
                evidence_list.append({
                    "id": f"ev_{uuid.uuid4().hex[:8]}",
                    "text": r.snippet,
                    "sourceId": source_id,
                    "supports": [],
                    "refutes": [claim_id],
                    "confidence": 0.7,
                })
        except Exception as e:
            logger.warning("Negation search failed for %s: %s", nq, e)
    
    return evidence_list, source_list


def _extract_domain(url: str) -> str:
    """Extract domain from URL."""
    try:
        from urllib.parse import urlparse
        return urlparse(url).netloc.replace("www.", "")
    except Exception:
        return ""


CROSS_REF_PROMPT = """You are Veracity, a fact-checking research assistant.
Compare new claims with existing workspace claims to find connections.

Existing claims in workspace:
{existing_claims}

New claims discovered:
{new_claims}

Evidence found:
{evidence}

Find connections between new and existing claims:
- "supports": new evidence backs existing claim
- "contradicts": new evidence contradicts existing claim  
- "related": topics are related but not directly supporting/contradicting

Return a JSON array of connection objects with:
- "from_id": existing claim ID
- "to_id": new claim ID
- "type": "supports" | "contradicts" | "related"
- "reason": brief explanation

Respond with JSON array only."""


async def _cross_reference(
    new_claims: list[dict],
    evidence: list[dict],
    existing_claims: list[dict],
) -> list[dict]:
    """Cross-reference new claims with existing workspace claims."""
    if not existing_claims:
        return []
    
    try:
        existing_str = json.dumps(existing_claims[:10])  # Limit to 10
        new_claims_str = json.dumps(new_claims)
        evidence_str = json.dumps([{"text": e["text"], "supports": e.get("supports", []), "refutes": e.get("refutes", [])} for e in evidence[:20]])
        
        response = await acompletion(
            model=settings.strong_model,
            messages=[
                {"role": "system", "content": CROSS_REF_PROMPT.format(
                    existing_claims=existing_str,
                    new_claims=new_claims_str,
                    evidence=evidence_str,
                )},
                {"role": "user", "content": "Find connections between new claims and existing workspace knowledge."},
            ],
            response_format={"type": "json_object"},
            temperature=0.3,
        )
        
        content = response.choices[0].message.content
        connections = json.loads(content)
        
        if isinstance(connections, dict) and "connections" in connections:
            connections = connections["connections"]
        elif not isinstance(connections, list):
            connections = []
        
        # Ensure IDs are strings
        for conn in connections:
            if "id" not in conn:
                conn["id"] = f"conn_{uuid.uuid4().hex[:6]}"
        
        return connections
        
    except Exception as e:
        logger.warning("Cross-reference failed: %s", e)
        return []


SYNTHESIZE_PROMPT = """You are Veracity, a fact-checking research assistant.
Analyze evidence for each claim and produce a verdict.

Claims:
{claims}

Evidence:
{evidence}

Sources:
{sources}

Cross-references:
{cross_refs}

For each claim, produce a verdict:
- "confirmed": strong supporting evidence, little/no contradicting
- "refuted": strong contradicting evidence, little/no supporting
- "contested": mixed evidence on both sides
- "unverifiable": not enough evidence to determine
- "pending": evidence gathering still in progress

Return a JSON array of verdict objects with:
- "id": claim ID
- "text": claim text  
- "verdict": one of confirmed|refuted|contested|unverifiable|pending
- "confidence": 0-1 confidence score
- "summary": one-paragraph explanation
- "evidence_for_count": number of supporting evidence items
- "evidence_against_count": number of refuting evidence items

Respond with JSON array only."""


async def _synthesize_verdicts(
    claims: list[dict],
    evidence: list[dict],
    sources: list[dict],
    cross_refs: list[dict],
) -> list[dict]:
    """Synthesize verdicts for each claim using STRONG_MODEL."""
    try:
        claims_str = json.dumps([{"id": c["id"], "text": c["text"]} for c in claims])
        evidence_str = json.dumps([{
            "text": e["text"],
            "supports": e.get("supports", []),
            "refutes": e.get("refutes", []),
        } for e in evidence])
        sources_str = json.dumps([{"url": s["url"], "title": s["title"]} for s in sources])
        cross_refs_str = json.dumps(cross_refs)
        
        response = await acompletion(
            model=settings.strong_model,
            messages=[
                {"role": "system", "content": SYNTHESIZE_PROMPT.format(
                    claims=claims_str,
                    evidence=evidence_str,
                    sources=sources_str,
                    cross_refs=cross_refs_str,
                )},
                {"role": "user", "content": "Produce verdicts for each claim based on the evidence."},
            ],
            response_format={"type": "json_object"},
            temperature=0.4,
        )
        
        content = response.choices[0].message.content
        verdicts = json.loads(content)
        
        # Ensure it's a list
        if isinstance(verdicts, dict) and "verdicts" in verdicts:
            verdicts = verdicts["verdicts"]
        elif not isinstance(verdicts, list):
            verdicts = []
        
        # Map to claim format
        result = []
        for claim in claims:
            matching = next((v for v in verdicts if v.get("id") == claim["id"] or v.get("claim_id") == claim["id"]), None)
            if matching:
                result.append({
                    "id": matching.get("id", claim["id"]),
                    "text": matching.get("text", claim["text"]),
                    "verdict": matching.get("verdict", "pending"),
                    "confidence": matching.get("confidence", 0.5),
                    "summary": matching.get("summary", ""),
                    "evidence_for_count": matching.get("evidence_for_count", 0),
                    "evidence_against_count": matching.get("evidence_against_count", 0),
                })
            else:
                # Count evidence for this claim
                for_count = sum(1 for e in evidence if claim["id"] in e.get("supports", []))
                against_count = sum(1 for e in evidence if claim["id"] in e.get("refutes", []))
                
                verdict = "pending"
                if for_count > 0 and against_count == 0:
                    verdict = "confirmed"
                elif against_count > 0 and for_count == 0:
                    verdict = "refuted"
                elif for_count > 0 and against_count > 0:
                    verdict = "contested"
                
                result.append({
                    "id": claim["id"],
                    "text": claim["text"],
                    "verdict": verdict,
                    "confidence": 0.5,
                    "summary": f"Found {for_count} supporting and {against_count} contradicting evidence.",
                    "evidence_for_count": for_count,
                    "evidence_against_count": against_count,
                })
        
        return result
        
    except Exception as e:
        logger.error("Synthesis failed: %s", e)
        # Fallback: compute verdicts from evidence counts
        result = []
        for claim in claims:
            for_count = sum(1 for e in evidence if claim["id"] in e.get("supports", []))
            against_count = sum(1 for e in evidence if claim["id"] in e.get("refutes", []))
            
            if for_count > against_count:
                verdict = "confirmed"
            elif against_count > for_count:
                verdict = "refuted"
            elif for_count > 0:
                verdict = "contested"
            else:
                verdict = "unverifiable"
            
            result.append({
                "id": claim["id"],
                "text": claim["text"],
                "verdict": verdict,
                "confidence": 0.5,
                "summary": f"Found {for_count} supporting and {against_count} contradicting evidence.",
                "evidence_for_count": for_count,
                "evidence_against_count": against_count,
            })
        
        return result
