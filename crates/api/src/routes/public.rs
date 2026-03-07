//! Community Notes, Search, and Tiers routes.

mod notes;
mod search;
mod tiers;

pub use notes::router as notes_router;
pub use search::router as search_router;
pub use tiers::router as tiers_router;
