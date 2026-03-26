"""Focus and Knowledge Graph models — data layer for Research/Investigation focuses."""
from datetime import datetime
from enum import StrEnum
from typing import Any

from pydantic import BaseModel, Field


class FocusType(StrEnum):
    RESEARCH = "research"
    INVESTIGATION = "investigation"


class FocusStatus(StrEnum):
    ACTIVE = "active"
    PAUSED = "paused"
    COMPLETED = "completed"
    ARCHIVED = "archived"


class ConfidenceLevel(StrEnum):
    LOW = "low"
    MEDIUM = "medium"
    HIGH = "high"
    VERY_HIGH = "very_high"


class NodeType(StrEnum):
    ENTITY = "entity"
    CONCEPT = "concept"
    CLAIM = "claim"
    SOURCE = "source"
    EVENT = "event"


class ProvenanceType(StrEnum):
    INQUIRY = "inquiry"
    ENGINE = "engine"
    USER = "user"


class Focus(BaseModel):
    id: str
    user_id: str
    type: FocusType
    title: str = "Untitled Focus"
    focus_statement: str | None = None
    status: FocusStatus = FocusStatus.ACTIVE
    engine_status: str | None = None
    created_at: datetime | None = None
    updated_at: datetime | None = None


class FocusCreate(BaseModel):
    type: FocusType
    title: str
    focus_statement: str | None = None


class FocusUpdate(BaseModel):
    title: str | None = None
    focus_statement: str | None = None
    status: FocusStatus | None = None
    engine_status: str | None = None


class KgNode(BaseModel):
    id: str
    focus_id: str
    label: str
    node_type: NodeType
    display_name: str | None = None
    confidence_score: float = 0.5
    confidence_level: ConfidenceLevel = ConfidenceLevel.LOW
    provenance_type: ProvenanceType
    provenance_id: str | None = None
    metadata: dict[str, Any] = Field(default_factory=dict)
    created_at: datetime | None = None
    updated_at: datetime | None = None


class KgNodeCreate(BaseModel):
    label: str
    node_type: NodeType
    display_name: str | None = None
    confidence_score: float = 0.5
    confidence_level: ConfidenceLevel = ConfidenceLevel.LOW
    provenance_type: ProvenanceType = ProvenanceType.ENGINE
    provenance_id: str | None = None
    metadata: dict[str, Any] = Field(default_factory=dict)


class KgEdge(BaseModel):
    id: str
    focus_id: str
    from_node_id: str
    to_node_id: str
    relationship_type: str
    label: str | None = None
    confidence_score: float = 0.5
    provenance_type: ProvenanceType
    provenance_id: str | None = None
    created_at: datetime | None = None


class KgEdgeCreate(BaseModel):
    from_node_id: str
    to_node_id: str
    relationship_type: str
    label: str | None = None
    confidence_score: float = 0.5
    provenance_type: ProvenanceType = ProvenanceType.ENGINE
    provenance_id: str | None = None
