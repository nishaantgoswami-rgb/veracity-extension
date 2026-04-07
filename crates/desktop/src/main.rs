//! Veracity Desktop Application
//!
//! A Tauri v2 desktop application for AI-powered forensic news analysis.
//!
//! ## Architecture
//!
//! This crate provides the desktop shell that wraps the `veracity-core` library.
//! The frontend (Svelte) communicates with Rust via Tauri commands defined in
//! the [`commands`] module.

#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod commands;
mod state;

use state::AppState;
use tauri::{Emitter, Manager};
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

/// Initialize the tracing subscriber for logging.
fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        // Default log level based on build mode
        if cfg!(debug_assertions) {
            EnvFilter::new("veracity_desktop=debug,veracity_core=debug,info")
        } else {
            EnvFilter::new("veracity_desktop=info,veracity_core=info,warn")
        }
    });

    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(filter)
        .init();
}

fn main() {
    // Initialize logging
    init_tracing();

    tracing::info!("Starting Veracity Desktop Application");

    // Build and run the Tauri application
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // Handle deep-link URLs passed as CLI arguments on Linux/Windows
            // When a second instance is launched with a URL, we receive it here
            // and can emit it to the frontend
            for arg in args {
                if arg.starts_with("veracity://") {
                    tracing::info!("Received deep-link URL from new instance: {}", arg);
                    // Emit to frontend for handling
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.emit("deep-link-url", arg);
                    }
                }
            }
        }))
        .invoke_handler(tauri::generate_handler![
            commands::fetch_feed,
            commands::fetch_subscription_articles,
            commands::scrape_article,
            commands::get_subscriptions,
            commands::add_subscription,
            commands::remove_subscription,
            // Articles
            commands::save_article,
            commands::get_article,
            commands::get_article_by_url,
            commands::get_articles,
            commands::get_recent_articles,
            commands::search_articles,
            commands::delete_article,
            commands::get_article_count,
            // Topics
            commands::get_topics,
            commands::follow_topic,
            commands::unfollow_topic,
            // Feed discovery
            commands::search_feeds,
            commands::get_feeds_by_category,
            commands::get_featured_feeds,
            commands::get_categories,
            commands::discover_feeds,
            commands::search_web,
            commands::search_and_discover,
            // Analysis (Ollama)
            commands::defluff_article,
            commands::quick_emotional_score,
            commands::check_ollama_status,
            commands::extract_facts,
            // Provenance (Primary Source Hunter)
            commands::trace_provenance,
            commands::quick_provenance_score,
            // Community Notes
            commands::find_community_notes,
            commands::get_community_notes_count,
            // Narrative Clustering
            commands::generate_heuristic_label,
            // Workspaces
            commands::create_workspace,
            commands::get_workspaces,
            commands::delete_workspace,
            commands::update_workspace,
            commands::get_workspace_detail,
            commands::promote_to_workspace,
            commands::add_workspace_source,
            commands::get_workspace_sources,
            commands::add_workspace_note,
            commands::get_workspace_notes,
            commands::get_monitor_count,
            commands::get_monitor_updates,
            commands::acknowledge_update,
            commands::acknowledge_all_updates,
            commands::toggle_monitoring,
            // Settings
            commands::get_searxng_url,
            commands::set_searxng_url,
            commands::test_searxng_connection,
            commands::get_llm_model,
            commands::set_llm_model,
            commands::get_llm_settings,
            commands::set_llm_settings,
            commands::test_llm_connection,
            // Media Forensics
            commands::extract_media_from_html,
            commands::extract_video_metadata,
            commands::check_timeline_mismatch,
            commands::get_article_media,
            commands::get_article_mismatches,
            commands::check_ytdlp_status,
            // Read State
            commands::mark_article_read,
            commands::mark_article_unread,
            commands::get_read_article_ids,
            commands::clear_read_history,
            // OAuth
            commands::start_oauth_server,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            tracing::info!("Veracity initializing...");

            // Initialize database asynchronously
            let db_path = AppState::default_db_path();
            tracing::info!(path = ?db_path, "Database path");

            // Spawn async initialization
            tauri::async_runtime::spawn(async move {
                match AppState::init(db_path).await {
                    Ok(state) => {
                        state.mark_ready(); // Signal ready
                        handle.manage(state);
                        tracing::info!("Database initialized and managed by Tauri");
                    }
                    Err(e) => {
                        tracing::error!(error = %e, "Failed to initialize database");
                        // App will still run but storage commands will fail gracefully
                    }
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Failed to run Veracity application");
}
