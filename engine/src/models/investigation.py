"""Investigation models — state tracking and Focus-scoped hypotheses / activity log.

State tracking models are used by the InvestigationRunner to track progress
through the six-phase investigation lifecycle. Focus-scoped models (hypotheses,
engine activity) are for the per-Focus investigation context.
"""

from datetime import datetime
from enum import StrEnum
from typing import Any

from pydantic import BaseModel, Field


class QueryType(StrEnum):
    """Classification of the investigation query."""

    FACTUAL = "factual"
    CURRENT_EVENTS = "current_events"
    CONTESTED = "contested"
    ADVERSARIAL = "adversarial"
    HISTORICAL = "historical"
    COMPARATIVE = "comparative"


class StabilityState(StrEnum):
    """Stability of the assistant's working mental model."""

    SHIFTING = "shifting"
    STABILIZING = "stabilizing"
    STABLE = "stable"


class Contradiction(BaseModel):
    """A detected contradiction between evidence."""

    evidence_id_1: str
    evidence_id_2: str
    description: str


class WorkingModel(BaseModel):
    """The assistant's evolving mental model of the investigation.

    This model tracks the assistant's understanding as it progresses through
    gather-analyze cycles. It grows with each iteration, capturing the
    current summary, confidence, key claims, open questions, and contradictions.
    """

    summary: str = ""  # prose summary of current understanding
    confidence: float = 0.0  # 0.0 to 1.0
    stability: StabilityState = StabilityState.SHIFTING
    key_claims: list[str] = Field(default_factory=list)
    open_questions: list[str] = Field(default_factory=list)
    contradictions: list[Contradiction] = Field(default_factory=list)
    iteration: int = 0  # gather-analyze cycle count


class InvestigationPhase(StrEnum):
    """Current phase of the investigation lifecycle.

    This is the v2 six-phase lifecycle. The v1 InvestigationPhase in
    orchestrator/types.py (decompose/search/extract/analyze/synthesize/complete)
    is kept for backward compatibility until the integration task swaps them.
    """

    UNDERSTANDING = "understanding"  # Phase 0
    PLANNING = "planning"  # Phase 1
    GATHERING = "gathering"  # Phase 2
    ANALYSIS = "analysis"  # Phase 3
    SYNTHESIS = "synthesis"  # Phase 4
    CRITIQUE = "critique"  # Phase 5
    COMPLETE = "complete"


class InvestigationState(BaseModel):
    """Full state of an in-progress investigation.

    This model tracks the complete state machine for an investigation,
    including the current phase, query type, working model, and iteration
    counts. The InvestigationRunner reads and writes this state throughout
    the investigation lifecycle.
    """

    id: str
    query: str
    phase: InvestigationPhase = InvestigationPhase.UNDERSTANDING
    query_type: QueryType | None = None
    working_model: WorkingModel = Field(default_factory=WorkingModel)
    line_of_inquiry_ids: list[str] = Field(default_factory=list)
    total_tool_calls: int = 0
    max_tool_calls: int = 30
    gather_analyze_cycles: int = 0
    max_cycles: int = 3


# --- Focus-scoped investigation models (hypotheses, activity log) ---


class HypothesisStatus(StrEnum):
    ACTIVE = "active"
    CONFIRMED = "confirmed"
    REFUTED = "refuted"
    ABANDONED = "abandoned"


class Hypothesis(BaseModel):
    id: str
    focus_id: str
    statement: str
    status: HypothesisStatus = HypothesisStatus.ACTIVE
    confidence_score: float = 0.5
    reasoning: str | None = None
    supporting_node_ids: list[str] = Field(default_factory=list)
    contradicting_node_ids: list[str] = Field(default_factory=list)
    created_at: datetime | None = None
    updated_at: datetime | None = None


class HypothesisCreate(BaseModel):
    statement: str
    status: HypothesisStatus = HypothesisStatus.ACTIVE
    confidence_score: float = 0.5
    reasoning: str | None = None
    supporting_node_ids: list[str] = Field(default_factory=list)
    contradicting_node_ids: list[str] = Field(default_factory=list)


class HypothesisUpdate(BaseModel):
    statement: str | None = None
    status: HypothesisStatus | None = None
    confidence_score: float | None = None
    reasoning: str | None = None
    supporting_node_ids: list[str] | None = None
    contradicting_node_ids: list[str] | None = None


class EngineActivity(BaseModel):
    id: str
    focus_id: str
    activity_kind: str
    message: str | None = None
    detail: dict[str, Any] | None = None
    node_ids: list[str] = Field(default_factory=list)
    created_at: datetime | None = None


class EngineActivityCreate(BaseModel):
    activity_kind: str
    message: str | None = None
    detail: dict[str, Any] | None = None
    node_ids: list[str] = Field(default_factory=list)
