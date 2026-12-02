//! Instant search over the indexes in memory.
//!
//! The window sends a [`SearchQuery`]; the work runs here, over the columns of each `ScanTree`,
//! and only a page of rows crosses the bridge. Nothing in this module touches the disk or deletes:
//! what the user does with a result goes through the usual cleanup pipeline.

pub mod engine;
pub mod export;
pub mod matcher;
pub mod pathmask;
pub mod query;
pub mod saved;

pub use engine::{node_identity, run, Cancelled, Hit, Outcome, MAX_ROWS};
pub use query::{CompiledQuery, SearchError, SearchQuery};
