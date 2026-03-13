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

use crate::AppState;

/// Strip `<think>...</think>` reasoning blocks from model output.
/// Reasoning models (MiniMax, DeepSeek-R1, etc.) wrap chain-of-thought in these tags.
fn strip_thinking_tags(text: &str) -> String {
    let mut result = text.to_string();
    // Remove all complete <think>...</think> blocks
    while let Some(start) = result.find("<think>") {
        if let Some(end) = result.find("</think>") {
            let block_end = end + "</think>".len();
            result = format!("{}{}", &result[..start], &result[block_end..]);
        } else {
            // Unclosed <think> block (truncated response) — remove from <think> to end
            result = result[..start].to_string();
            break;
        }
    }
    result.trim().to_string()
}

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

        eprintln!("[chat] LLM call starting...");
        let chat_result = provider.chat(task).await;
        eprintln!("[chat] LLM call finished, ok={}", chat_result.is_ok());

        match chat_result {
            Ok(response) => {
                let raw = response.message.content.clone();
                eprintln!("[chat] raw response len={}, first 300 chars: {:?}", raw.len(), &raw[..raw.len().min(300)]);
                let text = strip_thinking_tags(raw.trim());
                eprintln!("[chat] after strip len={}, first 300 chars: {:?}", text.len(), &text[..text.len().min(300)]);
                if text.is_empty() {
                    eprintln!("[chat] EMPTY after stripping — sending error");
                    yield Ok(Event::default().event("error").data(
                        "The model returned an empty response. This may happen with reasoning models. Please try again."
                    ));
                } else {
                    eprintln!("[chat] Sending delta+done events");
                    yield Ok(Event::default().event("delta").data(&text));
                    yield Ok(Event::default().event("done").data(&text));
                    eprintln!("[chat] Events sent OK");
                }
            }
            Err(e) => {
                eprintln!("[chat] LLM ERROR: {}", e);
                tracing::warn!(error = %e, "Chat LLM call failed");
                yield Ok(Event::default().event("error").data(format!(
                    "LLM error: {}. Check your provider settings.", e
                )));
            }
        }
    };

    Sse::new(stream)
}
