//! Analysis service operations (de-fluffing, emotional scoring, fact extraction).

use url::Url;
use veracity_core::{
    analysis::{ExtractedFact, MockFactExtractor},
    content::ArticlePipeline,
    DeFluffer, FactExtractor,
};

use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;
use crate::types::ArticleAnalysisResult;

/// Analyze article text to detect emotional language, fallacies, and produce neutral text.
pub async fn defluff_article(
    state: &ServiceState,
    url: Option<&str>,
    text: &str,
) -> ServiceResult<ArticleAnalysisResult> {
    let pipeline = ArticlePipeline::new();
    let mut extracted_article = None;
    let mut extraction_error = None;
    let mut llm_available = false;
    let mut llm_analysis = None;

    if let Some(url_str) = url {
        match Url::parse(url_str) {
            Ok(parsed_url) => {
                tracing::info!(url = %parsed_url, "Running deterministic extraction");
                match pipeline.extract(&parsed_url).await {
                    Ok(article) => {
                        extracted_article = Some(article);
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "Extraction failed, falling back to text");
                        extraction_error = Some(e.to_string());
                        let parsed = Url::parse(url_str).ok();
                        extracted_article = Some(pipeline.extract_from_text(text, parsed.as_ref()));
                    }
                }
            }
            Err(e) => {
                extraction_error = Some(format!("Invalid URL: {}", e));
            }
        }
    } else {
        let parsed = if !text.is_empty() {
            Some(Url::parse("https://unknown.com").unwrap())
        } else {
            None
        };
        extracted_article = Some(pipeline.extract_from_text(text, parsed.as_ref()));
    }

    let text_to_analyze = extracted_article
        .as_ref()
        .map(|a| a.cleaned_text.clone())
        .unwrap_or_else(|| text.to_string());

    if text_to_analyze.trim().is_empty() {
        return Ok(ArticleAnalysisResult {
            extracted: extracted_article,
            llm_analysis: None,
            extraction_error,
            llm_available: false,
        });
    }

    let settings = state.settings.read().await;
    let provider_id = settings.llm_provider.to_core();
    let model = settings.llm_model.clone();
    let registry = settings.to_provider_registry();
    drop(settings);

    if let Some(provider_impl) = registry.get_provider(provider_id) {
        llm_available = true;
        tracing::info!(text_len = text_to_analyze.len(), provider = ?provider_id, model = %model, "Starting LLM analysis");

        let defluffer = veracity_core::analysis::LlmDeFluffer::new(provider_impl, model);
        match defluffer.defluff(&text_to_analyze).await {
            Ok(result) => {
                llm_analysis = Some(result);
                tracing::info!("LLM analysis complete");
            }
            Err(e) => {
                tracing::warn!(error = %e, "LLM analysis failed");
            }
        }
    }

    Ok(ArticleAnalysisResult {
        extracted: extracted_article,
        llm_analysis,
        extraction_error,
        llm_available,
    })
}

/// Get a quick emotional score for text.
pub async fn quick_emotional_score(state: &ServiceState, text: &str) -> ServiceResult<f32> {
    if text.trim().is_empty() {
        return Ok(0.0);
    }

    let settings = state.settings.read().await;
    let provider_id = settings.llm_provider.to_core();
    let model = settings.llm_model.clone();
    let registry = settings.to_provider_registry();
    drop(settings);

    if let Some(provider_impl) = registry.get_provider(provider_id) {
        let defluffer = veracity_core::analysis::LlmDeFluffer::new(provider_impl, model);
        defluffer
            .quick_emotional_score(text)
            .await
            .map_err(|e| ServiceError::Internal(format!("Quick scoring failed: {}", e)))
    } else {
        Err(ServiceError::Internal(
            "No AI provider available".to_string(),
        ))
    }
}

/// Extract factual claims from article text.
pub async fn extract_facts(text: &str) -> ServiceResult<Vec<ExtractedFact>> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }

    tracing::info!(text_len = text.len(), "Starting fact extraction");

    let extractor = MockFactExtractor::new();
    let facts = extractor
        .extract_facts(text)
        .await
        .map_err(|e| ServiceError::Internal(format!("Fact extraction failed: {}", e)))?;

    tracing::info!(fact_count = facts.len(), "Fact extraction complete");
    Ok(facts)
}
