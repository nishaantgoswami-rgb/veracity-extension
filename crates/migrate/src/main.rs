//! CLI entry point for the TypeDB schema migration tool.

use clap::{Parser, Subcommand};

mod commands;
mod config;
mod error;
mod migration;
pub mod tracker;
mod typedb_ops;

#[derive(Parser)]
#[command(name = "veracity-migrate")]
#[command(about = "TypeDB schema migration tool for Veracity")]
struct Cli {
    /// PostgreSQL connection URL
    #[arg(long, env = "DATABASE_URL")]
    pg_url: Option<String>,

    /// TypeDB server host:port
    #[arg(long, env = "TYPEDB_HOST", default_value = "localhost:1729")]
    typedb_host: String,

    /// TypeDB database name
    #[arg(long, env = "TYPEDB_DATABASE", default_value = "veracity")]
    typedb_database: String,

    /// Path to migrations directory
    #[arg(long, default_value = "schemas/typedb/migrations")]
    migrations_dir: String,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show applied and pending migrations
    Status,
    /// Apply all pending migrations (or a specific version with --version)
    Apply {
        /// Apply only up to this migration version
        #[arg(long)]
        version: Option<u32>,
        /// Print TypeQL that would be executed without applying
        #[arg(long)]
        dry_run: bool,
        /// Skip interactive confirmation for unsafe migrations (use in CI)
        #[arg(long)]
        confirm: bool,
    },
    /// Validate migration files without applying (for CI)
    Validate {
        /// TypeDB host for validation (can be a throwaway instance)
        #[arg(long)]
        typedb_host: Option<String>,
    },
    /// Apply the full canonical schema to an empty database
    Fresh {
        /// Proceed even if database exists (will error if not empty)
        #[arg(long)]
        force: bool,
    },
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::INFO.into()),
        )
        .init();

    let cli = Cli::parse();

    let config = match config::MigrateConfig::with_cli_overrides(
        cli.pg_url,
        Some(cli.typedb_host),
        Some(cli.typedb_database),
        Some(cli.migrations_dir),
    ) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error loading config: {}", e);
            std::process::exit(1);
        }
    };

    let result = match cli.command {
        Command::Status => commands::status::run(&config).await,
        Command::Apply {
            version,
            dry_run,
            confirm,
        } => commands::apply::run(&config, version, dry_run, confirm).await,
        Command::Validate { typedb_host } => {
            commands::validate::run(&config, typedb_host.as_deref()).await
        }
        Command::Fresh { force } => commands::fresh::run(&config, force).await,
    };

    match result {
        Ok(()) => {}
        Err(e) => {
            let exit_code = match &e {
                error::MigrateError::TypeDbUnreachable => 2,
                error::MigrateError::TypeDb(veracity_typedb::TypeDbError::Connection(_)) => 2,
                error::MigrateError::ValidationMismatch { .. } => 1,
                error::MigrateError::ValidationError(_) => 1,
                _ => 1,
            };
            eprintln!("Error: {}", e);
            std::process::exit(exit_code);
        }
    }
}
