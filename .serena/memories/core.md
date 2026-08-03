# zed-rest-client — core

Rust WASM Zed extension executing HTTP requests from `.http`/`.rest` files. Package `zed_rest_client`. Entry: `src/lib.rs` (crate-type cdylib+rlib); `src/main.rs` is a thin shim (0% coverage acceptable, has its own test).

## Source map
- `src/config.rs` — EngineConfig/ExecutionMode/PanelConfig, settings parsing. 100% covered.
- `src/error_handler.rs` — RequestParseError + ExecutionError enums + Display. Main gap: Display arms for ExecutionError variants.
- `src/executor.rs` — `resolve_request()`, `blocking_error()`, `RequestExecution` (execute/in-flight/status). ~74-78%.
- `src/http/mod.rs`, `client.rs` (NativeHttpRequest conversion), `error.rs` (classify raw error strings), `executor.rs` (execute_native_limited + content_type_to_kind + EngineResponse). executor.rs is the biggest gap (~37.5%).
- `src/lib.rs` — ZedRestClientExtension: run_slash_command arms (check-tools, set-environment, send-request, cancel-request, re-run, clear-variables, save-response), settings helpers. 7.69% — big gap.
- `src/panel/{mod,assets,session,renderer}.rs` — response panel session + terminal ANSI renderer + highlight_json/xml/html.
- `src/request_parser.rs` — parses request blocks; HttpRequest/FileContext/HttpMethod/CursorPosition/HttpRequestBuilder. ~93%.
- `src/response_formatter.rs` — ExecutionStatus/HttpResponse/OutputType/TerminalOutput + format. ~92%.
- `src/variables/{auth,dynamic,environment,resolver,response_store}.rs` — env matrix from disk, {{var}}, @auth, dynamic values, response captures, ResolutionScopes. ~93-98%.

## Tests
tests/mod.rs: `mod contract; mod integration; mod unit;`. tests/unit/*_test.rs mirror lib modules; tests/contract empty stub; tests/integration/native_execution_test.rs conditionally gated on `integration_live` feature (citements of `extern crate zed_rest_client`). tests/unit/main_test.rs uses fake reader to test `load_environment_from_disk`/FileContext routes.

## Key invariants
- http_client::fetch() (host-mediated, zed_extension_api) can't run offline; all offline coverage exercises pure logic (conversion, formatting, parsing) or uses #[cfg(test)] seams.
- HttpResponse in zed_extension_api 0.1.0 has NO status code (only headers + body bytes).
- Resolution report (T022) renders redacted variable failures; response-variable store keyed by `ACTIVE_BUFFER_VAR_KEY`.
- Coverage rule: `cargo llvm-cov --all-targets --fail-under-lines 90` (PR-only job). Targets were 78.50% lines in the review session.

Memories: tech_stack, suggested_commands, conventions, task_completion.