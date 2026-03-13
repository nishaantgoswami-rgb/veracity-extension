//! Shared LLM call helpers for research modes.

use crate::state::ServiceState;
use crate::types::ResearchSource;
use veracity_core::llm::types::{ChatMessage, InferenceTask, MessageRole};

/// Return a string like "Today is Thursday, 13 March 2026." for LLM context.
pub fn current_date_context() -> String {
    let now = chrono::Local::now();
    now.format("Current date and time: %A, %d %B %Y, %H:%M:%S %Z.").to_string()
}

/// Strip `<think>...</think>` reasoning blocks from model output.
/// Reasoning models (MiniMax, DeepSeek-R1, etc.) wrap chain-of-thought in these tags.
pub fn strip_thinking_tags(text: &str) -> String {
    let mut result = text.to_string();
    while let Some(start) = result.find("<think>") {
        if let Some(end) = result.find("</think>") {
            let block_end = end + "</think>".len();
            result = format!("{}{}", &result[..start], &result[block_end..]);
        } else {
            result = result[..start].to_string();
            break;
        }
    }
    result.trim().to_string()
}

/// Build a context string from search results for LLM prompts.
pub fn build_search_context(
    search_results: &[veracity_core::discovery::WebSearchResult],
    max_results: usize,
) -> String {
    let mut context = String::new();
    for (i, r) in search_results.iter().take(max_results).enumerate() {
        context.push_str(&format!("[{}] {}\n", i + 1, r.title));
        let desc = r.description.trim();
        if !desc.is_empty() {
            context.push_str(&format!("    {}\n", desc));
        }
        context.push_str(&format!("    URL: {}\n\n", r.url));
    }
    context
}

/// Call the configured LLM with a system prompt and user prompt.
///
/// Returns `None` if no LLM is configured or the call fails.
/// Handles thinking-tag stripping and empty-response detection.
pub async fn call_llm(
    state: &ServiceState,
    system_prompt: &str,
    user_prompt: &str,
    temperature: f32,
    max_tokens: u32,
) -> Option<String> {
    let settings = state.settings.read().await;
    let provider_id = settings.llm_provider.to_core();
    let model = settings.llm_model.clone();
    let registry = settings.to_provider_registry();
    drop(settings);

    let provider = registry.get_provider(provider_id)?;

    if model.is_empty() {
        tracing::debug!("No LLM model configured, skipping synthesis");
        return None;
    }

    let task = InferenceTask::Chat {
        messages: vec![
            ChatMessage {
                role: MessageRole::System,
                content: system_prompt.to_string(),
                name: None,
            },
            ChatMessage {
                role: MessageRole::User,
                content: user_prompt.to_string(),
                name: None,
            },
        ],
        temperature: Some(temperature),
        max_tokens: Some(max_tokens),
        model: Some(model.clone()),
    };

    tracing::info!(provider = ?provider_id, model = %model, "LLM synthesis call");

    match provider.chat(task).await {
        Ok(response) => {
            let answer = strip_thinking_tags(response.message.content.trim());
            if answer.is_empty() {
                tracing::warn!("LLM returned empty answer after stripping");
                None
            } else {
                tracing::info!("LLM synthesis complete");
                Some(answer)
            }
        }
        Err(e) => {
            tracing::warn!(error = %e, "LLM synthesis failed");
            None
        }
    }
}

/// Try to synthesize a research answer using the configured LLM.
///
/// Uses the default generic research system prompt.
pub async fn build_llm_answer(
    state: &ServiceState,
    query: &str,
    sources: &[ResearchSource],
    search_results: &[veracity_core::discovery::WebSearchResult],
) -> Option<String> {
    let context = build_search_context(search_results, 8);

    let date = current_date_context();
    let system_prompt = format!(
        "{} You are a research assistant for Veracity, a fact-checking and \
        source-analysis platform. Given a user's research query and LIVE web search results, \
        synthesize a clear, well-structured analysis using ONLY the provided search results. \
        Do NOT use your training data — the search results contain the most current information. \
        Be concise and factual. Use markdown formatting. Cite sources by number [1], [2], etc. \
        Focus on answering the query, not listing sources.",
        date
    );

    let user_prompt = format!(
        "Research query: {}\n\nSearch results:\n{}\n\
        Synthesize a research briefing that addresses the query based on these sources.",
        query, context
    );

    let answer = call_llm(state, &system_prompt, &user_prompt, 0.3, 16384).await?;

    let mut full = format!(
        "## Research Results: {}\n\nFound {} sources.\n\n### Summary:\n\n{}\n\n",
        query,
        sources.len(),
        answer
    );
    full.push_str("### Sources:\n");
    for (i, s) in sources.iter().enumerate() {
        full.push_str(&format!("{}. [{}]({})\n", i + 1, s.title, s.url));
    }
    Some(full)
}

/// Build a template-based answer when no LLM is available.
pub fn build_default_answer(
    query: &str,
    sources: &[ResearchSource],
    search_results: &[veracity_core::discovery::WebSearchResult],
) -> (String, usize) {
    let mut answer = format!(
        "## Research Results: {}\n\nFound {} sources.\n\n",
        query,
        sources.len()
    );

    if !search_results.is_empty() {
        answer.push_str("### Summary:\n\n");
        for r in search_results.iter().take(5) {
            let desc = r.description.trim();
            if desc.is_empty() {
                answer.push_str(&format!("- **{}**\n\n", r.title));
            } else {
                answer.push_str(&format!("**{}**\n{}\n\n", r.title, desc));
            }
        }
    }

    answer.push_str("### Sources:\n");
    for (i, s) in sources.iter().enumerate() {
        answer.push_str(&format!("{}. [{}]({})\n", i + 1, s.title, s.url));
    }

    (answer, sources.len())
}
