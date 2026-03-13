//! Settings management service operations.

use url::Url;
use veracity_core::llm::types::ModelProviderId;
use veracity_core::llm::{ProviderAuth, ProviderConfig, ProviderRegistry};

use crate::error::{ServiceError, ServiceResult};
use crate::state::{LlmProvider, ServiceState};
use crate::types::{LlmConnectionStatus, LlmSettings, OllamaStatus, SearxngStatus};

/// Get the current search provider setting.
pub async fn get_searxng_url(state: &ServiceState) -> ServiceResult<Option<String>> {
    let settings = state.settings.read().await;
    if settings.search_provider == "duckduckgo" {
        Ok(Some("duckduckgo".to_string()))
    } else if settings.search_provider == "searxng" {
        Ok(settings.searxng_url.clone())
    } else {
        Ok(Some("veracity_cloud".to_string()))
    }
}

/// Set the search provider URL.
///
/// Accepts "duckduckgo", "veracity_cloud", or a SearXNG URL.
/// Calls `persist_fn` to save settings to platform-specific storage.
pub async fn set_searxng_url(
    state: &ServiceState,
    url: &str,
    persist_fn: Option<&(dyn Fn(&crate::state::AppSettings) -> Result<(), String> + Send + Sync)>,
) -> ServiceResult<bool> {
    let mut settings = state.settings.write().await;
    let trimmed = url.trim();

    if trimmed.is_empty() || trimmed == "veracity_cloud" {
        settings.search_provider = "duckduckgo".to_string();
        settings.searxng_url = None;
    } else if trimmed == "duckduckgo" {
        settings.search_provider = "duckduckgo".to_string();
        settings.searxng_url = None;
    } else {
        let _ = Url::parse(trimmed)
            .map_err(|e| ServiceError::InvalidUrl(format!("Invalid SearXNG URL: {}", e)))?;
        settings.search_provider = "searxng".to_string();
        settings.searxng_url = Some(trimmed.to_string());
    }

    if let Some(persist) = persist_fn {
        persist(&settings).map_err(|e| ServiceError::Storage(e))?;
    }

    Ok(true)
}

/// Test a SearXNG connection.
pub async fn test_searxng_connection(url: &str) -> ServiceResult<SearxngStatus> {
    if url.trim().is_empty() {
        return Err(ServiceError::InvalidUrl("URL cannot be empty".to_string()));
    }

    let parsed_url =
        Url::parse(url).map_err(|e| ServiceError::InvalidUrl(format!("Invalid URL: {}", e)))?;

    let test_url = format!(
        "{}/search?q=test&format=json&categories=general",
        parsed_url.as_str().trim_end_matches('/')
    );

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| ServiceError::ApiRequest(format!("HTTP client error: {}", e)))?;

    let response = client
        .get(&test_url)
        .send()
        .await
        .map_err(|e| ServiceError::ApiRequest(format!("Connection failed: {}", e)))?;

    let status_code = response.status();

    if status_code.is_success() {
        let body: serde_json::Value = response
            .json()
            .await
            .map_err(|e| ServiceError::ApiRequest(format!("Invalid JSON response: {}", e)))?;

        let has_results = body.get("results").map(|r| r.is_array()).unwrap_or(false);

        Ok(SearxngStatus {
            available: true,
            url: url.to_string(),
            message: if has_results {
                "SearXNG is working correctly".to_string()
            } else {
                "Connected but no results returned".to_string()
            },
        })
    } else {
        Ok(SearxngStatus {
            available: false,
            url: url.to_string(),
            message: format!("HTTP error: {}", status_code),
        })
    }
}

/// Get the currently selected LLM model.
pub async fn get_llm_model(state: &ServiceState) -> ServiceResult<String> {
    let settings = state.settings.read().await;
    Ok(settings.llm_model.clone())
}

/// Set the LLM model.
pub async fn set_llm_model(
    state: &ServiceState,
    model: &str,
    persist_fn: Option<&(dyn Fn(&crate::state::AppSettings) -> Result<(), String> + Send + Sync)>,
) -> ServiceResult<bool> {
    let mut settings = state.settings.write().await;
    settings.llm_model = model.to_string();
    tracing::info!(model = %model, "LLM model changed");

    if let Some(persist) = persist_fn {
        persist(&settings).map_err(|e| ServiceError::Storage(e))?;
    }

    Ok(true)
}

/// Get all LLM settings.
pub async fn get_llm_settings(state: &ServiceState) -> ServiceResult<LlmSettings> {
    let settings = state.settings.read().await;
    let provider_str = settings.llm_provider.to_core().to_string();
    Ok(LlmSettings {
        provider: provider_str,
        endpoint: settings.llm_endpoint.clone(),
        has_api_key: settings.llm_api_key.is_some(),
        api_key: settings.llm_api_key.clone(),
        model: settings.llm_model.clone(),
    })
}

/// Update LLM settings.
pub async fn set_llm_settings(
    state: &ServiceState,
    provider: &str,
    endpoint: &str,
    api_key: Option<&str>,
    model: &str,
    persist_fn: Option<&(dyn Fn(&crate::state::AppSettings) -> Result<(), String> + Send + Sync)>,
) -> ServiceResult<bool> {
    let mut settings = state.settings.write().await;

    settings.llm_provider = match LlmProvider::from_str(provider) {
        Some(p) => p,
        None => {
            return Err(ServiceError::InvalidInput(format!(
                "Unknown LLM provider: {}",
                provider
            )));
        }
    };

    if !endpoint.trim().is_empty() {
        let _ = Url::parse(endpoint)
            .map_err(|e| ServiceError::InvalidUrl(format!("Invalid endpoint URL: {}", e)))?;
        settings.llm_endpoint = endpoint.to_string();
    } else {
        settings.llm_endpoint = LlmProvider::default_endpoint(&settings.llm_provider);
    }

    if let Some(key) = api_key {
        if key.is_empty() {
            settings.llm_api_key = None;
        } else {
            settings.llm_api_key = Some(key.to_string());
        }
    }

    settings.llm_model = model.to_string();

    tracing::info!(
        provider = ?settings.llm_provider,
        endpoint = %settings.llm_endpoint,
        has_key = settings.llm_api_key.is_some(),
        model = %settings.llm_model,
        "LLM settings updated"
    );

    if let Some(persist) = persist_fn {
        persist(&settings).map_err(|e| ServiceError::Storage(e))?;
    }

    Ok(true)
}

/// Check LLM provider status.
pub async fn check_llm_status(state: &ServiceState) -> ServiceResult<OllamaStatus> {
    let settings = state.settings.read().await;
    let endpoint = settings.llm_endpoint.clone();
    let provider = settings.llm_provider.clone();
    let api_key = settings.llm_api_key.clone();
    drop(settings);

    check_llm_status_with_params(&provider, &endpoint, api_key).await
}

/// Check LLM status with explicit parameters.
pub async fn check_llm_status_with_params(
    provider: &LlmProvider,
    endpoint: &str,
    api_key: Option<String>,
) -> ServiceResult<OllamaStatus> {
    let provider_id = provider.to_core();

    let auth = if let Some(ref key) = api_key {
        ProviderAuth::with_api_key(key.clone())
    } else if provider_id.requires_api_key() {
        return Ok(OllamaStatus {
            available: false,
            models: vec![],
            default_model: String::new(),
            has_default_model: false,
        });
    } else {
        ProviderAuth::for_ollama()
    };

    let config = ProviderConfig {
        provider_id,
        endpoint: Some(endpoint.to_string()),
        auth,
    };

    let registry = ProviderRegistry::from_single(config);

    match registry.test_provider(provider_id).await {
        Ok(result) => {
            let models: Vec<String> = result.models.iter().map(|m| m.id.clone()).collect();
            Ok(OllamaStatus {
                available: result.success,
                models: models.clone(),
                default_model: models.first().cloned().unwrap_or_default(),
                has_default_model: !models.is_empty(),
            })
        }
        Err(_) => Ok(OllamaStatus {
            available: false,
            models: vec![],
            default_model: String::new(),
            has_default_model: false,
        }),
    }
}

/// Test LLM connection with arbitrary parameters.
pub async fn test_llm_connection(
    provider: &str,
    endpoint: &str,
    api_key: Option<&str>,
) -> ServiceResult<LlmConnectionStatus> {
    let provider_id = match ModelProviderId::try_from(provider) {
        Ok(id) => id,
        Err(e) => {
            return Ok(LlmConnectionStatus {
                available: false,
                models: vec![],
                message: e,
            });
        }
    };

    let auth = if let Some(key) = api_key {
        ProviderAuth::with_api_key(key.to_string())
    } else if provider_id.requires_api_key() {
        return Ok(LlmConnectionStatus {
            available: false,
            models: vec![],
            message: "API key required".to_string(),
        });
    } else {
        ProviderAuth::for_ollama()
    };

    let config = ProviderConfig {
        provider_id,
        endpoint: Some(endpoint.to_string()),
        auth,
    };

    let registry = ProviderRegistry::from_single(config);

    match registry.test_provider(provider_id).await {
        Ok(result) => {
            if result.success {
                Ok(LlmConnectionStatus {
                    available: true,
                    models: result.models.iter().map(|m| m.id.clone()).collect(),
                    message: format!("Connected successfully (latency: {}ms)", result.latency_ms),
                })
            } else {
                Ok(LlmConnectionStatus {
                    available: false,
                    models: vec![],
                    message: result.error.unwrap_or_else(|| "Unknown error".to_string()),
                })
            }
        }
        Err(e) => Ok(LlmConnectionStatus {
            available: false,
            models: vec![],
            message: format!("Connection failed: {}", e),
        }),
    }
}

/// Get available models from the configured provider.
pub async fn get_models(state: &ServiceState) -> ServiceResult<Vec<String>> {
    let status = check_llm_status(state).await?;
    Ok(status.models)
}
