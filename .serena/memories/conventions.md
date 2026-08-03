# zed-rest-client — conventions

- Code style: rustfmt max_width=100; clippy::all denied (with `#![deny(clippy::all)]` at lib.rs top); no dead code warnings tolerated (use #[allow(dead_code)] where a public seam is kept for tests/host).
- Doc comments (`//!` module-level, `///` item-level) are used; keep them concise.
- Error model: enums in error_handler.rs (`RequestParseError`, `ExecutionError`) with hand-written Display impls (not thiserror derive), unified via `.to_string()` for slash-command output; `anyhow` used in helpers returning `zed::Result`.
- Tests: integration tests in tests/unit/<module>_test.rs using public API only (`zed_rest_client::...`); no #[cfg(test)] inside src except where a pure-logic seam is required (preferred seam pattern: pure fn like map_host_response). Unit tests inside a src module use `crate::...` and `#[doc(hidden)]` re-exports where pan myself needed but no comment.
- Slash-command design: run_slash_command arms match command.name; settings_read helpers private on the extension; environment_runtime reloads env per dispatch; resolution_scopes carried via `ResolutionScopes` struct in variables/resolver.rs.
- Seams for offline coverage: pure functions that take headers/body/body_limit and return EngineResponse (no http_client dependency). Avoid touching host API in those.
- Comms: extension must remain Send+Sync (Mutex fields); no statics.