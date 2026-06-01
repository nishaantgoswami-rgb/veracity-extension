//! Tauri command handlers for the Veracity desktop application.
//!
//! These commands bridge the frontend UI with the veracity-core business logic.
//! All commands are async and return serializable types that Tauri can handle.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use url::Url;
use veracity_core::{
    analysis::ExtractedFact, ingestion::WebContentScraper, CatalogEntry, ContentScraper, CoreError,
    FeedItem, ScrapedContent,
};

use veracity_service::ServiceError;

use crate::state::{AppState, DesktopSettings};

#[allow(unused_imports)]
use lazy_static::lazy_static;

/// Error type for Tauri commands.
///
/// This wraps internal errors into a format that Tauri can serialize
/// and send to the frontend.
#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error("Invalid URL: {0}")]
    InvalidUrl(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Feed fetch failed: {0}")]
    FeedFetch(String),

    #[error("Content scrape failed: {0}")]
    ContentScrape(String),

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("State not initialized: {0}")]
    #[allow(dead_code)] // Reserved for future use
    StateNotInitialized(String),

    #[error("API request failed: {0}")]
    ApiRequest(String),

    #[error("Internal error: {0}")]
    #[allow(dead_code)] // Reserved for future use
    Internal(String),
}

// Implement Serialize for CommandError so Tauri can return it to the frontend
impl Serialize for CommandError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl From<CoreError> for CommandError {
    fn from(err: CoreError) -> Self {
        match err {
            CoreError::FeedFetch(msg) => CommandError::FeedFetch(msg),
            CoreError::FeedParse(msg) => CommandError::FeedFetch(msg),
            CoreError::ContentScrape(msg) => CommandError::ContentScrape(msg),
            CoreError::Storage(msg) => CommandError::Storage(msg),
            CoreError::InvalidUrl(msg) => CommandError::InvalidUrl(msg),
            CoreError::Analysis(msg) => CommandError::Internal(msg),
            CoreError::LlmInference(msg) => CommandError::Internal(msg),
            CoreError::MediaExtraction(msg) => CommandError::Internal(msg),
            CoreError::ReadabilityExtraction(msg) => CommandError::ContentScrape(msg),
            CoreError::Network(e) => CommandError::ApiRequest(e.to_string()),
            CoreError::Serialization(e) => CommandError::Internal(e.to_string()),
            CoreError::Io(e) => CommandError::Internal(e.to_string()),
            CoreError::KgExtraction(msg) => CommandError::Internal(msg),
        }
    }
}

impl From<ServiceError> for CommandError {
    fn from(err: ServiceError) -> Self {
        match err {
            ServiceError::InvalidUrl(msg) => CommandError::InvalidUrl(msg),
            ServiceError::InvalidInput(msg) => CommandError::InvalidInput(msg),
            ServiceError::FeedFetch(msg) => CommandError::FeedFetch(msg),
            ServiceError::ContentScrape(msg) => CommandError::ContentScrape(msg),
            ServiceError::Storage(msg) => CommandError::Storage(msg),
            ServiceError::ApiRequest(msg) => CommandError::ApiRequest(msg),
            ServiceError::Internal(msg) => CommandError::Internal(msg),
            ServiceError::NotFound(msg) => CommandError::Storage(msg),
        }
    }
}

/// Result type alias for Tauri commands
pub type CommandResult<T> = Result<T, CommandError>;

// Re-export service DTOs used by Tauri commands
use veracity_service::types::Subscription;

#[tauri::command]
pub async fn fetch_feed(url: String) -> CommandResult<Vec<FeedItem>> {
    Ok(veracity_service::feed::fetch_feed(&url).await?)
}

#[tauri::command]
pub async fn fetch_subscription_articles(
    url: String,
    subscription_type: String,
) -> CommandResult<Vec<FeedItem>> {
    Ok(veracity_service::feed::fetch_subscription_articles(&url, &subscription_type).await?)
}

/// Scrape and extract readable content from a web page.
///
/// # Arguments
/// * `url` - The article URL to scrape
///
/// # Returns
/// Extracted content including title, text, and embedded links.
#[tauri::command]
pub async fn scrape_article(url: String) -> CommandResult<ScrapedContent> {
    // Parse and validate the URL
    let parsed_url =
        Url::parse(&url).map_err(|e| CommandError::InvalidUrl(format!("{}: {}", url, e)))?;

    // Create scraper and scrape the content
    let scraper = WebContentScraper::new();

    // Verify URL is scrapeable
    if !scraper.is_scrapeable(&parsed_url) {
        return Err(CommandError::InvalidUrl(format!(
            "URL scheme not supported for scraping: {}",
            parsed_url.scheme()
        )));
    }

    let content = scraper
        .scrape(&parsed_url)
        .await
        .map_err(|e| CommandError::ContentScrape(e.to_string()))?;

    tracing::info!(
        url = %parsed_url,
        title = %content.title,
        word_count = content.word_count,
        "Successfully scraped article"
    );

    Ok(content)
}

#[tauri::command]
pub async fn get_subscriptions(state: State<'_, AppState>) -> CommandResult<Vec<Subscription>> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::feed::get_subscriptions(&state).await?)
}

#[tauri::command]
pub async fn add_subscription(
    state: State<'_, AppState>,
    url: String,
    name: String,
    source_type: Option<String>,
    tags: Option<Vec<String>>,
) -> CommandResult<Subscription> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(
        veracity_service::feed::add_subscription(&state, &url, &name, source_type.as_deref(), tags)
            .await?,
    )
}

#[tauri::command]
pub async fn remove_subscription(state: State<'_, AppState>, id: String) -> CommandResult<bool> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::feed::remove_subscription(&state, &id).await?)
}

// ============================================================================
// Article Commands
// ============================================================================

use veracity_service::types::{
    Article, CategoryInfo, DiscoveredFeedInfo, SaveArticleInput, SourceDiscoveryResult, Topic,
    WebSearchResultInfo,
};

#[tauri::command]
pub async fn save_article(
    state: State<'_, AppState>,
    input: SaveArticleInput,
) -> CommandResult<Article> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::article::save_article(&state, input).await?)
}

#[tauri::command]
pub async fn get_article(state: State<'_, AppState>, id: String) -> CommandResult<Option<Article>> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::article::get_article(&state, &id).await?)
}

#[tauri::command]
pub async fn get_article_by_url(
    state: State<'_, AppState>,
    url: String,
) -> CommandResult<Option<Article>> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::article::get_article_by_url(&state, &url).await?)
}

#[tauri::command]
pub async fn get_articles(
    state: State<'_, AppState>,
    source_feed: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> CommandResult<Vec<Article>> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(
        veracity_service::article::get_articles(&state, source_feed.as_deref(), limit, offset)
            .await?,
    )
}

#[tauri::command]
pub async fn get_recent_articles(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> CommandResult<Vec<Article>> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::article::get_recent_articles(&state, limit).await?)
}

#[tauri::command]
pub async fn search_articles(
    state: State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> CommandResult<Vec<Article>> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::article::search_articles(&state, &query, limit).await?)
}

#[tauri::command]
pub async fn delete_article(state: State<'_, AppState>, id: String) -> CommandResult<bool> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::article::delete_article(&state, &id).await?)
}

#[tauri::command]
pub async fn get_article_count(state: State<'_, AppState>) -> CommandResult<usize> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::article::get_article_count(&state).await?)
}

// ============================================================================
// Topic Commands
// ============================================================================

#[tauri::command]
pub async fn get_topics(state: State<'_, AppState>) -> CommandResult<Vec<Topic>> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::topic::get_topics(&state).await?)
}

#[tauri::command]
pub async fn follow_topic(
    state: State<'_, AppState>,
    name: String,
    query: Option<String>,
    description: Option<String>,
) -> CommandResult<Topic> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::topic::follow_topic(
        &state,
        &name,
        query.as_deref(),
        description.as_deref(),
    )
    .await?)
}

#[tauri::command]
pub async fn unfollow_topic(state: State<'_, AppState>, id: String) -> CommandResult<bool> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::topic::unfollow_topic(&state, &id).await?)
}

// ============================================================================
// Feed Discovery Commands
// ============================================================================

#[tauri::command]
pub async fn search_feeds(query: String) -> CommandResult<Vec<CatalogEntry>> {
    Ok(veracity_service::discovery::search_feeds(&query).await?)
}

#[tauri::command]
pub async fn get_feeds_by_category(category: String) -> CommandResult<Vec<CatalogEntry>> {
    Ok(veracity_service::discovery::get_feeds_by_category(&category).await?)
}

#[tauri::command]
pub async fn get_featured_feeds() -> CommandResult<Vec<CatalogEntry>> {
    Ok(veracity_service::discovery::get_featured_feeds().await?)
}

#[tauri::command]
pub async fn get_categories() -> CommandResult<Vec<CategoryInfo>> {
    Ok(veracity_service::discovery::get_categories().await?)
}

#[tauri::command]
pub async fn discover_feeds(url: String) -> CommandResult<Vec<DiscoveredFeedInfo>> {
    Ok(veracity_service::discovery::discover_feeds(&url).await?)
}

#[tauri::command]
pub async fn search_web(
    state: State<'_, AppState>,
    query: String,
) -> CommandResult<Vec<WebSearchResultInfo>> {
    Ok(veracity_service::discovery::search_web(&state, &query).await?)
}

#[tauri::command]
pub async fn search_and_discover(
    app: AppHandle,
    state: State<'_, AppState>,
    query: String,
    include_web_search: bool,
) -> CommandResult<SourceDiscoveryResult> {
    // Wrap app.emit as a callback for the service layer's streaming discovery
    let app_clone = app.clone();
    let callback: veracity_service::discovery::DiscoveryCallback = Box::new(move |info| {
        let _ = app_clone.emit("discovered-source", info);
    });

    let result = veracity_service::discovery::search_and_discover(
        &state,
        &query,
        include_web_search,
        Some(callback),
    )
    .await?;

    let _ = app.emit("discovery-complete", ());
    Ok(result)
}

// ============================================================================
// Analysis Commands (Ollama DeFluffer)
// ============================================================================

use veracity_service::types::{ArticleAnalysisResult, OllamaStatus};

#[tauri::command]
pub async fn defluff_article(
    state: State<'_, AppState>,
    url: Option<String>,
    text: String,
) -> CommandResult<ArticleAnalysisResult> {
    Ok(veracity_service::analysis::defluff_article(&state, url.as_deref(), &text).await?)
}

#[tauri::command]
pub async fn quick_emotional_score(state: State<'_, AppState>, text: String) -> CommandResult<f32> {
    Ok(veracity_service::analysis::quick_emotional_score(&state, &text).await?)
}

#[tauri::command]
pub async fn extract_facts(text: String) -> CommandResult<Vec<ExtractedFact>> {
    Ok(veracity_service::analysis::extract_facts(&text).await?)
}

#[tauri::command]
pub async fn check_ollama_status(state: State<'_, AppState>) -> CommandResult<OllamaStatus> {
    Ok(veracity_service::settings::check_llm_status(&state).await?)
}

// ============================================================================
// Provenance Commands (Primary Source Hunter)
// ============================================================================

use veracity_service::types::EvidenceChainInfo;

#[tauri::command]
pub async fn trace_provenance(
    article_url: String,
    article_title: String,
    links: Vec<String>,
    claim: Option<String>,
) -> CommandResult<EvidenceChainInfo> {
    Ok(veracity_service::provenance::trace_provenance(
        &article_url,
        &article_title,
        &links,
        claim.as_deref(),
    )
    .await?)
}

#[tauri::command]
pub async fn quick_provenance_score(article_url: String, links: Vec<String>) -> CommandResult<u8> {
    Ok(veracity_service::provenance::quick_provenance_score(&article_url, &links).await?)
}

// ============================================================================
// Community Notes Commands
// ============================================================================

use veracity_service::types::CommunityNoteMatchInfo;

#[tauri::command]
pub async fn find_community_notes(
    state: State<'_, AppState>,
    url: String,
) -> CommandResult<CommunityNoteMatchInfo> {
    Ok(veracity_service::community::find_community_notes(&state, &url).await?)
}

#[tauri::command]
pub async fn get_community_notes_count(state: State<'_, AppState>) -> CommandResult<usize> {
    Ok(veracity_service::community::get_community_notes_count(&state).await?)
}

// ============================================================================
// Narrative Clustering Commands
// ============================================================================

/// Generate a heuristic label for a set of article titles.
/// This is a fast, offline fallback that doesn't require Ollama.
#[tauri::command]
pub fn generate_heuristic_label(titles: Vec<String>) -> String {
    veracity_core::narrative::heuristic_label(&titles)
}

// ============================================================================
// Settings Commands
// ============================================================================

use veracity_service::types::{LlmConnectionStatus, LlmSettings, SearxngStatus};

#[tauri::command]
pub async fn get_searxng_url(state: State<'_, AppState>) -> CommandResult<Option<String>> {
    Ok(veracity_service::settings::get_searxng_url(&state).await?)
}

#[tauri::command]
pub async fn set_searxng_url(state: State<'_, AppState>, url: String) -> CommandResult<bool> {
    let persist = |settings: &veracity_service::state::AppSettings| {
        settings.save_to_disk().map_err(|e| e.to_string())
    };
    Ok(veracity_service::settings::set_searxng_url(&state, &url, Some(&persist)).await?)
}

#[tauri::command]
pub async fn test_searxng_connection(url: String) -> CommandResult<SearxngStatus> {
    Ok(veracity_service::settings::test_searxng_connection(&url).await?)
}

#[tauri::command]
pub async fn get_llm_model(state: State<'_, AppState>) -> CommandResult<String> {
    Ok(veracity_service::settings::get_llm_model(&state).await?)
}

#[tauri::command]
pub async fn set_llm_model(state: State<'_, AppState>, model: String) -> CommandResult<bool> {
    let persist = |settings: &veracity_service::state::AppSettings| {
        settings.save_to_disk().map_err(|e| e.to_string())
    };
    Ok(veracity_service::settings::set_llm_model(&state, &model, Some(&persist)).await?)
}

#[tauri::command]
pub async fn get_llm_settings(state: State<'_, AppState>) -> CommandResult<LlmSettings> {
    Ok(veracity_service::settings::get_llm_settings(&state).await?)
}

#[tauri::command]
pub async fn set_llm_settings(
    state: State<'_, AppState>,
    provider: String,
    endpoint: String,
    api_key: Option<String>,
    model: String,
) -> CommandResult<bool> {
    let persist = |settings: &veracity_service::state::AppSettings| {
        settings.save_to_disk().map_err(|e| e.to_string())
    };
    Ok(veracity_service::settings::set_llm_settings(
        &state,
        &provider,
        &endpoint,
        api_key.as_deref(),
        &model,
        Some(&persist),
    )
    .await?)
}

#[tauri::command]
pub async fn test_llm_connection(
    _state: State<'_, AppState>,
    provider: String,
    endpoint: String,
    api_key: Option<String>,
) -> CommandResult<LlmConnectionStatus> {
    Ok(
        veracity_service::settings::test_llm_connection(&provider, &endpoint, api_key.as_deref())
            .await?,
    )
}

// ============================================================================
// Media Forensics Commands
// ============================================================================

use veracity_service::types::{MediaArtifactInfo, TimelineMismatchInfo, YtdlpStatus};

#[tauri::command]
pub async fn extract_media_from_html(html: String, base_url: String) -> CommandResult<Vec<String>> {
    Ok(veracity_service::media::extract_media_from_html(&html, &base_url).await?)
}

#[tauri::command]
pub async fn extract_video_metadata(url: String) -> CommandResult<MediaArtifactInfo> {
    Ok(veracity_service::media::extract_video_metadata(&url).await?)
}

#[tauri::command]
pub async fn check_timeline_mismatch(
    video_url: String,
    article_publish_date: String,
) -> CommandResult<Option<TimelineMismatchInfo>> {
    Ok(veracity_service::media::check_timeline_mismatch(&video_url, &article_publish_date).await?)
}

#[tauri::command]
pub async fn get_article_media(
    state: State<'_, AppState>,
    article_id: String,
) -> CommandResult<Vec<MediaArtifactInfo>> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::media::get_article_media(&state, &article_id).await?)
}

#[tauri::command]
pub async fn get_article_mismatches(
    state: State<'_, AppState>,
    article_id: String,
) -> CommandResult<Vec<TimelineMismatchInfo>> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::media::get_article_mismatches(&state, &article_id).await?)
}

#[tauri::command]
pub async fn check_ytdlp_status() -> CommandResult<YtdlpStatus> {
    Ok(veracity_service::media::check_ytdlp_status().await?)
}

// ============================================================================
// Read State Commands
// ============================================================================

use uuid::Uuid as CommandUuid;
use veracity_core::storage::sqlite::SqliteReadStateRepository;

#[tauri::command]
pub async fn mark_article_read(
    state: State<'_, AppState>,
    article_id: String,
) -> CommandResult<bool> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    let id = CommandUuid::parse_str(&article_id)
        .map_err(|e| CommandError::InvalidInput(format!("Invalid article ID: {e}")))?;
    let repo = SqliteReadStateRepository::new(state.pool.clone());
    Ok(veracity_service::read_state::mark_article_read(&repo, id, None).await?)
}

#[tauri::command]
pub async fn mark_article_unread(
    state: State<'_, AppState>,
    article_id: String,
) -> CommandResult<bool> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    let id = CommandUuid::parse_str(&article_id)
        .map_err(|e| CommandError::InvalidInput(format!("Invalid article ID: {e}")))?;
    let repo = SqliteReadStateRepository::new(state.pool.clone());
    Ok(veracity_service::read_state::mark_article_unread(&repo, id, None).await?)
}

#[tauri::command]
pub async fn get_read_article_ids(state: State<'_, AppState>) -> CommandResult<Vec<String>> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    let repo = SqliteReadStateRepository::new(state.pool.clone());
    let ids = veracity_service::read_state::get_read_article_ids(&repo, None).await?;
    Ok(ids.into_iter().map(|id| id.to_string()).collect())
}

#[tauri::command]
pub async fn clear_read_history(state: State<'_, AppState>) -> CommandResult<usize> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    let repo = SqliteReadStateRepository::new(state.pool.clone());
    Ok(veracity_service::read_state::clear_read_history(&repo, None).await?)
}

// ============================================================================
// OAuth Loopback Server
// ============================================================================

/// OAuth callback data received from the loopback server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthCallback {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

/// Fixed port for OAuth loopback server.
/// Register this in Zitadel as: http://127.0.0.1:19420/callback
const OAUTH_LOOPBACK_PORT: u16 = 19420;

/// Start a loopback OAuth server and return the port.
/// The server will listen for a single OAuth callback, emit an event, then shut down.
#[tauri::command]
pub async fn start_oauth_server(app: AppHandle) -> CommandResult<u16> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    // Bind to fixed port on localhost (must be registered in OAuth provider)
    let listener = TcpListener::bind(format!("127.0.0.1:{}", OAUTH_LOOPBACK_PORT))
        .await
        .map_err(|e| {
            CommandError::ApiRequest(format!(
                "Failed to bind OAuth server on port {}: {}",
                OAUTH_LOOPBACK_PORT, e
            ))
        })?;

    let port = OAUTH_LOOPBACK_PORT;

    tracing::info!(port = port, "Started OAuth loopback server");

    // Spawn a task to handle the callback
    let app_handle = app.clone();
    tokio::spawn(async move {
        // Wait for a connection (with timeout)
        let accept_result = tokio::time::timeout(
            std::time::Duration::from_secs(300), // 5 minute timeout
            listener.accept(),
        )
        .await;

        let (mut socket, _) = match accept_result {
            Ok(Ok(conn)) => conn,
            Ok(Err(e)) => {
                tracing::error!("Failed to accept OAuth connection: {}", e);
                return;
            }
            Err(_) => {
                tracing::warn!("OAuth server timed out waiting for callback");
                return;
            }
        };

        // Read the HTTP request
        let (reader, mut writer) = socket.split();
        let mut buf_reader = BufReader::new(reader);
        let mut request_line = String::new();

        if buf_reader.read_line(&mut request_line).await.is_err() {
            tracing::error!("Failed to read OAuth callback request");
            return;
        }

        tracing::debug!("OAuth callback request: {}", request_line.trim());

        // Parse the callback URL to extract parameters
        // Request line format: "GET /callback?code=...&state=... HTTP/1.1"
        let callback = if let Some(path) = request_line.split_whitespace().nth(1) {
            let url = format!("http://localhost{}", path);
            if let Ok(parsed) = url::Url::parse(&url) {
                let params: std::collections::HashMap<_, _> =
                    parsed.query_pairs().into_owned().collect();
                OAuthCallback {
                    code: params.get("code").cloned(),
                    state: params.get("state").cloned(),
                    error: params.get("error").cloned(),
                    error_description: params.get("error_description").cloned(),
                }
            } else {
                OAuthCallback {
                    code: None,
                    state: None,
                    error: Some("Invalid callback URL".to_string()),
                    error_description: None,
                }
            }
        } else {
            OAuthCallback {
                code: None,
                state: None,
                error: Some("Invalid request".to_string()),
                error_description: None,
            }
        };

        // Emit the callback event to the frontend
        tracing::info!(
            "Emitting oauth-callback event: code={:?}, state={:?}, error={:?}",
            callback.code.as_ref().map(|c| &c[..8.min(c.len())]),
            callback.state.as_ref().map(|s| &s[..8.min(s.len())]),
            callback.error
        );

        // Try emitting to the main window specifically
        if let Some(window) = app_handle.get_webview_window("main") {
            if let Err(e) = window.emit("oauth-callback", &callback) {
                tracing::error!("Failed to emit OAuth callback to main window: {}", e);
            } else {
                tracing::info!("OAuth callback event emitted to main window successfully");
            }
        } else {
            tracing::warn!("Main window not found, emitting globally");
            if let Err(e) = app_handle.emit("oauth-callback", &callback) {
                tracing::error!("Failed to emit OAuth callback event: {}", e);
            } else {
                tracing::info!("OAuth callback event emitted successfully");
            }
        }

        // Send a success response
        let success_html = if callback.error.is_some() {
            r#"<!DOCTYPE html>
<html>
<head><title>Login Failed</title></head>
<body style="font-family: system-ui; display: flex; justify-content: center; align-items: center; height: 100vh; margin: 0; background: #0d1117; color: #f0f6fc;">
<div style="text-align: center;">
<h1 style="color: #f85149;">Login Failed</h1>
<p>Please close this tab and try again.</p>
</div>
</body>
</html>"#
        } else {
            r#"<!DOCTYPE html>
<html>
<head><title>Login Successful</title></head>
<body style="font-family: system-ui; display: flex; justify-content: center; align-items: center; height: 100vh; margin: 0; background: #0d1117; color: #f0f6fc;">
<div style="text-align: center;">
<h1 style="color: #3fb950;">Login Successful!</h1>
<p>You can close this tab and return to Veracity.</p>
</div>
</body>
</html>"#
        };

        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            success_html.len(),
            success_html
        );

        if let Err(e) = writer.write_all(response.as_bytes()).await {
            tracing::error!("Failed to send OAuth response: {}", e);
        }

        tracing::info!("OAuth callback processed, server shutting down");
    });

    Ok(port)
}

// ============================================================================
// Workspace Commands
// ============================================================================

use veracity_service::types::{Workspace, WorkspaceDetail, WorkspaceNoteInfo, WorkspaceSourceInfo};

#[tauri::command]
pub async fn create_workspace(
    state: State<'_, AppState>,
    name: String,
    description: Option<String>,
) -> CommandResult<Workspace> {
    Ok(veracity_service::workspace::create_workspace(
        &state.service,
        name,
        description,
        None,
        None,
        None,
    )
    .await?)
}

#[tauri::command]
pub async fn get_workspaces(state: State<'_, AppState>) -> CommandResult<Vec<Workspace>> {
    Ok(veracity_service::workspace::get_workspaces(&state.service, None).await?)
}

#[tauri::command]
pub async fn delete_workspace(state: State<'_, AppState>, id: String) -> CommandResult<bool> {
    Ok(veracity_service::workspace::delete_workspace(&state.service, &id, None).await?)
}

#[tauri::command]
pub async fn update_workspace(
    state: State<'_, AppState>,
    id: String,
    name: String,
    description: Option<String>,
) -> CommandResult<Workspace> {
    Ok(
        veracity_service::workspace::update_workspace(&state.service, &id, None, name, description)
            .await?,
    )
}

#[tauri::command]
pub async fn get_workspace_detail(
    state: State<'_, AppState>,
    id: String,
) -> CommandResult<WorkspaceDetail> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::workspace::get_workspace_detail(&state.service, &id, None).await?)
}

use veracity_service::types::{PromoteWorkspaceRequest, PromoteWorkspaceResponse};

#[tauri::command]
pub async fn promote_to_workspace(
    state: State<'_, AppState>,
    input: PromoteWorkspaceRequest,
) -> CommandResult<PromoteWorkspaceResponse> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }

    // Validate engine.auto_start is only valid for investigation workspaces
    if input.engine.auto_start && input.workspace_type == "research" {
        return Err(CommandError::InvalidInput(
            "engine.auto_start is not valid for research workspaces".to_string(),
        ));
    }

    // Create the workspace
    let (workspace, detail) = veracity_service::workspace::promote_workspace(
        &state.service,
        input.workspace_type.clone(),
        input.template.clone(),
        input.title.clone(),
        input.description.clone(),
        None,
        input.monitoring.enabled,
        input.engine.auto_start,
    )
    .await?;

    let workspace_id = workspace.id.clone();

    // Seed content from the payload (non-blocking)
    let mut seeded_notes = 0;
    let mut seeded_sources = 0;
    let seeded_artifacts = input.seed.as_ref().map(|s| s.artifacts.len()).unwrap_or(0);

    if let Some(seed) = &input.seed {
        // Extract notes from seed
        let note_contents: Vec<String> = seed.notes.iter().map(|n| n.content.clone()).collect();

        // Extract sources from seed
        let source_tuples: Vec<(String, Option<String>)> = seed
            .sources
            .iter()
            .map(|s| (s.url.clone(), s.title.clone()))
            .collect();

        match veracity_service::workspace::seed_workspace_content(
            &state.service,
            &workspace_id,
            note_contents,
            source_tuples,
        )
        .await
        {
            Ok((notes, sources)) => {
                seeded_notes = notes;
                seeded_sources = sources;
            }
            Err(e) => {
                tracing::warn!(workspace_id = %workspace_id, error = %e, "Failed to seed workspace content");
            }
        }
    }

    // Determine if engine was started
    let engine_started = workspace.engine_status.as_deref() == Some("active");

    let promotion_result = veracity_service::types::PromotionResult {
        seeded_sources,
        seeded_artifacts,
        seeded_notes,
        engine_started,
    };

    tracing::info!(
        workspace_id = %workspace_id,
        seeded_notes = seeded_notes,
        seeded_sources = seeded_sources,
        engine_started = engine_started,
        "Workspace promotion completed"
    );

    Ok(PromoteWorkspaceResponse {
        workspace,
        detail,
        promotion_result,
    })
}

// Workspace Source Commands
#[tauri::command]
pub async fn add_workspace_source(
    state: State<'_, AppState>,
    workspace_id: String,
    url: String,
    title: Option<String>,
    source_type: Option<String>,
) -> CommandResult<WorkspaceSourceInfo> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::workspace::add_workspace_source(
        &state.service,
        &workspace_id,
        None,
        &url,
        title.as_deref(),
        source_type.as_deref(),
    )
    .await?)
}

#[tauri::command]
pub async fn get_workspace_sources(
    state: State<'_, AppState>,
    workspace_id: String,
) -> CommandResult<Vec<WorkspaceSourceInfo>> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(
        veracity_service::workspace::get_workspace_sources(&state.service, &workspace_id, None)
            .await?,
    )
}

// Workspace Note Commands
#[tauri::command]
pub async fn add_workspace_note(
    state: State<'_, AppState>,
    workspace_id: String,
    content: String,
    note_type: Option<String>,
) -> CommandResult<WorkspaceNoteInfo> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::workspace::add_workspace_note(
        &state.service,
        &workspace_id,
        None,
        &content,
        note_type.as_deref(),
    )
    .await?)
}

#[tauri::command]
pub async fn get_workspace_notes(
    state: State<'_, AppState>,
    workspace_id: String,
) -> CommandResult<Vec<WorkspaceNoteInfo>> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(
        veracity_service::workspace::get_workspace_notes(&state.service, &workspace_id, None)
            .await?,
    )
}

// Monitor Commands
use veracity_service::monitor::MonitorUpdate as MonitorUpdateInfo;

#[tauri::command]
pub async fn get_monitor_count(state: State<'_, AppState>) -> CommandResult<usize> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::monitor::count_unacknowledged(&state.service).await?)
}

#[tauri::command]
pub async fn get_monitor_updates(
    state: State<'_, AppState>,
    workspace_id: String,
    include_acknowledged: bool,
) -> CommandResult<Vec<MonitorUpdateInfo>> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(
        veracity_service::monitor::get_updates(&state.service, &workspace_id, include_acknowledged)
            .await?,
    )
}

#[tauri::command]
pub async fn acknowledge_update(state: State<'_, AppState>, id: String) -> CommandResult<bool> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::monitor::acknowledge_update(&state.service, &id).await?)
}

#[tauri::command]
pub async fn acknowledge_all_updates(
    state: State<'_, AppState>,
    workspace_id: String,
) -> CommandResult<usize> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(veracity_service::monitor::acknowledge_all(&state.service, &workspace_id).await?)
}

#[tauri::command]
pub async fn toggle_monitoring(
    state: State<'_, AppState>,
    workspace_id: String,
    enabled: bool,
) -> CommandResult<bool> {
    if !state.is_ready() {
        return Err(CommandError::StateNotInitialized(
            "Database initializing".into(),
        ));
    }
    Ok(
        veracity_service::monitor::toggle_monitoring(&state.service, &workspace_id, enabled)
            .await?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_error_serialization() {
        let error = CommandError::InvalidUrl("bad url".to_string());
        let serialized = serde_json::to_string(&error).unwrap();
        assert!(serialized.contains("Invalid URL"));
    }

    #[test]
    fn test_subscription_serialization() {
        let sub = Subscription {
            id: "test-id".to_string(),
            feed_url: "https://example.com/feed".to_string(),
            name: "Test Feed".to_string(),
            subscription_type: "rss".to_string(),
            source_type: "independent".to_string(),
            journalist_name: Some("Jane Doe".to_string()),
            tags: vec!["news".to_string(), "tech".to_string()],
            is_active: true,
            last_fetched: None,
            created_at: "2024-01-01T00:00:00Z".to_string(),
        };

        let json = serde_json::to_string(&sub).unwrap();
        let deserialized: Subscription = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.id, sub.id);
        assert_eq!(deserialized.name, sub.name);
        assert_eq!(deserialized.feed_url, sub.feed_url);
        assert_eq!(deserialized.tags, sub.tags);
    }
}
