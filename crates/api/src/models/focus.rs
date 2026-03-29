//! Focus, KG node, and KG edge models matching the Postgres schema.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// A focus (research or investigation) from the `focuses` table.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Focus {
    pub id: String,
    pub user_id: String,
    #[sqlx(rename = "type")]
    #[serde(rename = "type")]
    pub focus_type: String,
    pub title: String,
    pub focus_statement: Option<String>,
    pub status: String,
    pub engine_status: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Focus with linked inquiry IDs (returned by GET /focuses/{id}).
#[derive(Debug, Clone, Serialize)]
#[allow(dead_code)]
pub struct FocusWithInquiries {
    #[serde(flatten)]
    pub focus: Focus,
    pub inquiry_ids: Vec<String>,
}

/// Request body for creating a focus.
#[derive(Debug, Deserialize)]
pub struct CreateFocusRequest {
    #[serde(rename = "type")]
    pub focus_type: String,
    pub title: String,
    pub focus_statement: Option<String>,
}

/// Request body for updating a focus.
#[derive(Debug, Deserialize)]
pub struct UpdateFocusRequest {
    pub title: Option<String>,
    pub focus_statement: Option<String>,
    pub status: Option<String>,
    pub engine_status: Option<String>,
}

/// A linked inquiry record from `inquiry_focus_links` joined with `inquiries`.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct InquiryLink {
    pub id: String,
    pub user_id: String,
    pub title: String,
    pub status: String,
    pub query: String,
    pub language: String,
    pub response_text: Option<String>,
    pub sources: serde_json::Value,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub linked_at: DateTime<Utc>,
    pub linked_by: String,
}

/// A knowledge graph node from the `kg_nodes` table.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct KgNode {
    pub id: String,
    pub focus_id: String,
    pub label: String,
    pub node_type: String,
    pub display_name: Option<String>,
    pub confidence_score: f32,
    pub confidence_level: String,
    pub provenance_type: String,
    pub provenance_id: Option<String>,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// A KG node with its connected edges (returned by GET /focuses/{id}/kg/nodes/{node_id}).
#[derive(Debug, Clone, Serialize)]
#[allow(dead_code)]
pub struct KgNodeWithEdges {
    #[serde(flatten)]
    pub node: KgNode,
    pub edges: Vec<KgEdge>,
}

/// A knowledge graph edge from the `kg_edges` table.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct KgEdge {
    pub id: String,
    pub focus_id: String,
    pub from_node_id: String,
    pub to_node_id: String,
    pub relationship_type: String,
    pub label: Option<String>,
    pub confidence_score: f32,
    pub provenance_type: String,
    pub provenance_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Request body for creating a KG node.
#[derive(Debug, Deserialize)]
pub struct CreateKgNodeRequest {
    pub label: String,
    pub node_type: String,
    pub display_name: Option<String>,
    #[serde(default = "default_confidence_score")]
    pub confidence_score: f32,
    #[serde(default = "default_confidence_level")]
    pub confidence_level: String,
    #[serde(default = "default_provenance_type")]
    pub provenance_type: String,
    pub provenance_id: Option<String>,
    pub metadata: Option<serde_json::Value>,
    /// Whether to run entity deduplication. Default: true.
    /// Set to false for bulk imports where speed is more important.
    #[serde(default = "default_dedup_enabled")]
    pub dedup_enabled: bool,
    /// Jaro-Winkler similarity threshold for fuzzy dedup matching.
    /// Only used when `dedup_enabled` is true. Default: 0.92.
    pub dedup_threshold: Option<f64>,
}

fn default_dedup_enabled() -> bool {
    true
}

/// Request body for updating a KG node.
#[derive(Debug, Deserialize)]
pub struct UpdateKgNodeRequest {
    pub label: Option<String>,
    pub display_name: Option<String>,
    pub confidence_score: Option<f32>,
    pub confidence_level: Option<String>,
    pub metadata: Option<serde_json::Value>,
}

/// Request body for creating a KG edge.
#[derive(Debug, Deserialize)]
pub struct CreateKgEdgeRequest {
    pub from_node_id: String,
    pub to_node_id: String,
    pub relationship_type: String,
    pub label: Option<String>,
    #[serde(default = "default_confidence_score")]
    pub confidence_score: f32,
    #[serde(default = "default_provenance_type")]
    pub provenance_type: String,
    pub provenance_id: Option<String>,
}

fn default_confidence_score() -> f32 {
    0.5
}

fn default_confidence_level() -> String {
    "low".to_string()
}

fn default_provenance_type() -> String {
    "engine".to_string()
}
