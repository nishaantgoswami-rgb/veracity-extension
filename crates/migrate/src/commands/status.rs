//! Status command handler.

use crate::config::MigrateConfig;
use crate::error::Result;

/// Show applied and pending migrations.
pub async fn run(_config: &MigrateConfig) -> Result<()> {
    println!("Status command not yet implemented");
    Ok(())
}
