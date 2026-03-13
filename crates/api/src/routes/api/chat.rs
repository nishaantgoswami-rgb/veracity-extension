//! Chat routes: /api/chat/*
//!
//! Provides a conversational LLM endpoint using the configured provider.

use axum::{
    extract::State,
    response::sse::{Event, Sse},
    routing::post,
    Json, Router,
};
use futures::stream::Stream;
use serde::Deserialize;
use std::convert::Infallible;
use veracity_core::llm::types::{ChatMessage, InferenceTask, MessageRole};
use veracity_service::research::llm::strip_thinking_tags;

use crate::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/chat/stream", post(chat_stream))
}

#[derive(Deserialize)]
struct ChatRequest {
    messages: Vec<ChatMessageInput>,
}

#[derive(Deserialize)]
struct ChatMessageInput {
    role: String,
    content: String,
}

/// SSE streaming chat endpoint.
///
/// Emits the following named events:
/// - `status`  – progress indicator
/// - `delta`   – incremental text chunk (full text so far)
/// - `done`    – final complete response text
/// - `error`   – error description on failure
async fn chat_stream(
    State(state): State<AppState>,
    Json(input): Json<ChatRequest>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = async_stream::stream! {
        yield Ok(Event::default().event("status").data("thinking"));

        let settings = state.service.settings.read().await;
        let provider_id = settings.llm_provider.to_core();
        let model = settings.llm_model.clone();
        let registry = settings.to_provider_registry();
        drop(settings);

        let provider = match registry.get_provider(provider_id) {
            Some(p) => p,
            None => {
                yield Ok(Event::default().event("error").data(
                    "No LLM provider configured. Go to Settings to set up an LLM provider."
                ));
                return;
            }
        };

        if model.is_empty() {
            yield Ok(Event::default().event("error").data(
                "No LLM model selected. Go to Settings to choose a model."
            ));
            return;
        }

        // Build chat messages with a system prompt
        let system_prompt = "You are Veracity, an AI research assistant specializing in \
            fact-checking, source analysis, and investigative research. You help users \
            verify claims, analyze sources, and understand complex topics. \
            Be concise, factual, and helpful. Use markdown formatting when appropriate. \
            If a user greets you or asks a casual question, respond naturally. \
            If they ask about a topic that would benefit from web sources, let them know \
            they can use the Deep Research or Primary Source modes for source-backed answers.";

        let mut messages = vec![ChatMessage {
            role: MessageRole::System,
            content: system_prompt.to_string(),
            name: None,
        }];

        for msg in &input.messages {
            let role = match msg.role.as_str() {
                "user" => MessageRole::User,
                "assistant" => MessageRole::Assistant,
                "system" => MessageRole::System,
                _ => MessageRole::User,
            };
            messages.push(ChatMessage {
                role,
                content: msg.content.clone(),
                name: None,
            });
        }

        let task = InferenceTask::Chat {
            messages,
            temperature: Some(0.7),
            max_tokens: Some(16384),
            model: Some(model.clone()),
        };

        tracing::info!(provider = ?provider_id, model = %model, "Chat request");

        let chat_result = provider.chat(task).await;

        match chat_result {
            Ok(response) => {
                let raw = response.message.content.clone();
                let text = strip_thinking_tags(raw.trim());
                if text.is_empty() {
                    yield Ok(Event::default().event("error").data(
                        "The model returned an empty response. This may happen with reasoning models. Please try again."
                    ));
                } else {
                    yield Ok(Event::default().event("delta").data(&text));
                    yield Ok(Event::default().event("done").data(&text));
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "Chat LLM call failed");
                yield Ok(Event::default().event("error").data(format!(
                    "LLM error: {}. Check your provider settings.", e
                )));
            }
        }
    };

    Sse::new(stream)
}
