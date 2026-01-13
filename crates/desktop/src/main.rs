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
        .invoke_handler(tauri::generate_handler![
            commands::fetch_feed,
            commands::scrape_article,
            commands::get_subscriptions,
            commands::add_subscription,
            commands::remove_subscription,
            // Feed discovery
            commands::search_feeds,
            commands::get_feeds_by_category,
            commands::get_featured_feeds,
            commands::get_categories,
            commands::discover_feeds,
        ])
        .setup(|app| {
            tracing::info!(
                "Veracity initialized with app handle: {:?}",
                app.handle().clone()
            );
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Failed to run Veracity application");
}
