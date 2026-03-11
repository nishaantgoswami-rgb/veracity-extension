//! Research routes: /api/research/*

use axum::{
    extract::State,
    response::sse::{Event, Sse},
    routing::post,
    Json, Router,
};
use futures::stream::Stream;
use serde::Deserialize;
use std::convert::Infallible;

use super::{RouteError, RouteResult};
use crate::AppState;
use veracity_service::types::{ResearchQueryInput, ResearchResult};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/research/query", post(research_query))
        .route("/research/query/stream", post(research_query_stream))
        .route("/research/deep", post(deep_research))
}

async fn research_query(
    State(state): State<AppState>,
    Json(input): Json<ResearchQueryInput>,
) -> RouteResult<ResearchResult> {
    veracity_service::research::research_query(&state.service, input)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct DeepResearchBody {
    query: String,
    max_depth: Option<u8>,
}

async fn deep_research(
    State(state): State<AppState>,
    Json(body): Json<DeepResearchBody>,
) -> RouteResult<ResearchResult> {
    veracity_service::research::deep_research(&state.service, &body.query, body.max_depth)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

/// SSE streaming wrapper around [`research_query`].
///
/// Emits the following named events:
/// - `status`  – progress indicator (e.g. "searching")
/// - `sources` – JSON array of [`ResearchSource`]s
/// - `answer`  – the synthesised answer text
/// - `done`    – the full [`ResearchResult`] as JSON
/// - `error`   – error description on failure
async fn research_query_stream(
    State(state): State<AppState>,
    Json(input): Json<ResearchQueryInput>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = async_stream::stream! {
        // Signal the client that research is underway.
        yield Ok(Event::default().event("status").data("searching"));

        match veracity_service::research::research_query(&state.service, input).await {
            Ok(result) => {
                // Emit sources as soon as they're available.
                if let Ok(sources_json) = serde_json::to_string(&result.sources) {
                    yield Ok(Event::default().event("sources").data(sources_json));
                }

                // Emit the answer text on its own event so the UI can display
                // it independently of the full payload.
                yield Ok(Event::default().event("answer").data(&result.answer));

                // Emit the complete result so the client has all metadata.
                if let Ok(done_json) = serde_json::to_string(&result) {
                    yield Ok(Event::default().event("done").data(done_json));
                }
            }
            Err(e) => {
                yield Ok(Event::default().event("error").data(e.to_string()));
            }
        }
    };

    Sse::new(stream)
}
