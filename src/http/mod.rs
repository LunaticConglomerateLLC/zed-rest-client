//! Native HTTP execution engine.
//!
//! This module implements the native execution path for HTTP requests using
//! `zed_extension_api::http_client::fetch()`. No `reqwest`/`tokio` are used —
//! the Zed host mediates all network I/O (see `research.md`).

pub mod client;
pub mod error;
pub mod executor;
