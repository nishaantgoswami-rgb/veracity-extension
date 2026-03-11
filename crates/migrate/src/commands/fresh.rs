//! Fresh command handler.

use crate::config::MigrateConfig;
use crate::error::Result;

/// Apply the full canonical schema to an empty database.
pub async fn run(_config: &MigrateConfig, _force: bool) -> Result<()> {
    println!("Fresh command not yet implemented");
    Ok(())
}
