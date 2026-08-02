//! Integrated response viewer panels.
//!
//! Renders [`HttpResponse`] content for the terminal panel using ANSI styling.
//! This phase targets the terminal panel (see `research.md`); an interactive
//! webview tree is deferred.

pub mod assets;
pub mod renderer;
pub mod session;
