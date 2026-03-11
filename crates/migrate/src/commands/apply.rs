//! Apply command handler.

use crate::config::MigrateConfig;
use crate::error::Result;

/// Apply pending migrations to the database.
pub async fn run(
    _config: &MigrateConfig,
    _version: Option<u32>,
    _dry_run: bool,
    _confirm: bool,
) -> Result<()> {
    println!("Apply command not yet implemented");
    Ok(())
}
