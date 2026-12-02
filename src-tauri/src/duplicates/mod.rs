//! Duplicate files by content.
//!
//! [`scan`] groups the files of the index by size, then by a partial hash and then by the hash of
//! the whole content. [`select`] holds the rule that one copy always stays and checks it again on
//! the disk right before anything is deleted; the deletion itself is the usual cleanup pipeline.
//! [`hardlink`] replaces a copy with a hard link to another.

pub mod cache;
pub mod export;
pub mod files;
pub mod hardlink;
pub mod link_guard;
pub mod scan;
pub mod select;
