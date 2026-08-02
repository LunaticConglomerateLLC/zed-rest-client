# Tasks: Native HTTP Execution Engine & Integrated Response Viewer

**Input**: Design documents from `/specs/003-native-http-engine-response-viewer/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

**Tests**: The constitution mandates the TDD Red-Green-Refactor cycle and ≥90% coverage. Therefore every implementation phase includes test tasks writted FIRST (fail before production code). Non-production artifacts (.scm, .toml, .md) are exempt from test-first ordering.

**Organization**: Tasks are grouped by user story so each story can be implemented and tested independently.

**Technical baseline (from research.md)**: The native engine uses `zed_extension_api::http_client::fetch()` (sync from extension's view, host-mediated I/O). NO `reqwest`/`tokio` — WASM sandbox cannot spawn threads. Response panel renders to the terminal panel via `zed::SlashCommandOutput`/task output with ANSI styling. CLI fallback path (httpYac) is retained behind a config flag.

## Path Conventions

- Single project: `src/`, `tests/` at repository root (Zed WASM extension).

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Project initialization and basic structure for the native engine, panel, and config modules.

- [ ] T001 Create `src/http/` module directory with `mod.rs` declaring `client`, `executor`, `error` submodules
- [ ] T002 Create `src/panel/` module directory with `mod.rs` declaring `session`, `renderer`, `assets` submodules
- [ ] T003 [P] Create `src/config.rs` with default `EngineConfig` / `PanelConfig` constants
- [ ] T004 [P] Update `src/lib.rs` module declarations to include `http`, `panel`, `config`
- [ ] T005 [P] Add config schema (`http.*` keys) to `extension.toml`
- [ ] T006 Configure `cargo clippy -- -D warnings` and `cargo fmt` hooks in CI config to pass on all new modules

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core infrastructure that MUST be complete before ANY user story. All stories depend on the error model and the engine's request/response conversion layer.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete.

### Tests for Foundational (written FIRST, fail before implementation)

- [ ] T007 [P] Unit test for `HttpMethod` → zed `http_client::HttpMethod` mapping (7 methods) in `tests/unit/http_error_test.rs`
- [ ] T008 [P] Unit test that `Custom(String)` method maps to an unsupported-method error in `tests/unit/http_error_test.rs`
- [ ] T009 [P] Unit test for `HttpRequest` → engine request conversion (URL, headers, body) in `tests/unit/http_client_test.rs`
- [ ] T010 [P] Unit test that an invalid (non-http(s)) URL returns `InvalidUrl` in `tests/unit/http_client_test.rs`

### Implementation for Foundational

- [ ] T011 [P] Add `UnsupportedMethod(String)` variant to `ExecutionError` in `src/error_handler.rs`
- [ ] T012 [P] Add `InvalidUrl` / `NetworkError` / `TimeoutError` / `InvalidResponseFormat` usage consistent with `contracts/http-engine.md` error mapping in `src/error_handler.rs`
- [ ] T013 [P] Create `HttpRequest → NativeHttpRequest` conversion implementing `TryFrom<HttpRequest>` in `src/http/client.rs`
- [ ] T014 [P] Create `zed http_client::HttpResponse → HttpResponse` conversion with body-kind detection harness in `src/http/executor.rs`
- [ ] T015 [P] Create `HttpResponseBodyKind` enum (Json/Xml/Html/Text/Binary) in `src/panel/renderer.rs`

**Checkpoint**: Foundation ready — request conversion layer and error model are testable. All user stories build on these.

---

## Phase 3: User Story 1 - Execute Requests via Native HTTP Engine (Priority: P1) 🎯 MVP

**Goal**: Disable external-CLI dependency. Execute GET/POST/PUT/DELETE/PATCH/OPTIONS/HEAD natively via `zed_extension_api::http_client::fetch()` (FR-001), with configurable CLI fallback (FR-002), 30s timeout (FR-011), automatic decompression (FR-013), and friendly errors (FR-010).

**Independent Test**: From a `.http` file with httpYac/kulala_cli NOT installed, send a GET to a reachable endpoint — response arrives within 30s (quickstart scenario 1, 3).

### Tests for User Story 1 (written FIRST, fail before implementation)

- [ ] T016 [P] [US1] Contract test that `http_client::HttpRequest::builder()` yields method+url+headers for a GET in `tests/contract/mod.rs` / `tests/unit/http_client_test.rs`
- [ ] T017 [P] [US1] Unit test timeout enforcement produces `TimeoutError(timeout_ms)` in `tests/unit/http_executor_test.rs`
- [ ] T018 [P] [US1] Unit test DNS failure maps to `NetworkError("DNS")` in `tests/unit/http_executor_test.rs`
- [ ] T019 [P] [US1] Integration test end-to-end native GET against `https://httpbin.org/get` returns `Completed` in `tests/integration/native_execution_test.rs`

### Implementation for User Story 1

- [ ] T020 [P] [US1] Implement `EngineConfig` → `EngineOptions` assembly (timeout_ms=30000, follow_redirects, tls_verify) in `src/config.rs`
- [ ] T021 [P] [US1] Implement request-timing wrapper measuring `execution_time_ms` around `fetch()` in `src/http/executor.rs`
- [ ] T022 [US1] Wire native `execute()` path in `src/executor.rs` (rewritten to call `src/http/` engine; defaults to native when `http.executionMode = "native"`)
- [ ] T023 [US1] Implement `NativeHttpRequest` mapping + sanitized error mapping in `src/http/client.rs` and `src/http/error.rs`
- [ ] T024 [US1] Keep CLI fallback (httpYac) reachable when `http.executionMode = "cli"` in `src/executor.rs`
- [ ] T025 [US1] Surface friendly error text for DNS/refused/TLS/timeout (no raw strings) via `ExecutionError` display in `src/http/error.rs`
- [ ] T026 [US1] Update `src/lib.rs` `run_slash_command` `/send-request` to invoke the native engine end-to-end

**Checkpoint**: User Story 1 fully functional — native requests execute with no CLI tools and report friendly errors.

---

## Phase 4: User Story 2 - View Response in a Dedicated Panel (Priority: P1)

**Goal**: Render status code (color-coded), headers, response time, and body in a non-terminal panel (FR-003, FR-004, FR-014), accessible via keybinding (FR-005).

**Independent Test**: Send a request; a panel opens showing color-coded status, headers as key/value rows, and body; stays open while editing the `.http` file (quickstart scenario 1, 2).

### Tests for User Story 2 (written FIRST, fail before implementation)

- [ ] T027 [P] [US2] Unit test status-code → color mapping (2xx green, 3xx yellow, 4xx/5xx red) in `tests/unit/panel_renderer_test.rs`
- [ ] T028 [P] [US2] Unit test header key/value formatting in `tests/unit/panel_renderer_test.rs`
- [ ] T029 [P] [US2] Unit test response body dispatch by `HttpResponseBodyKind` in `tests/unit/panel_renderer_test.rs`
- [ ] T030 [P] [US2] Unit test that render output is idempotent for a fixed `HttpResponse` in `tests/unit/panel_renderer_test.rs`

### Implementation for User Story 2

- [ ] T031 [P] [US2] Extend `HttpResponse` with `body_kind` and `truncated` fields in `src/response_formatter.rs`
- [ ] T032 [P] [US2] Implement status-line ANSI color renderer per `contracts/response-panel.md` in `src/panel/renderer.rs`
- [ ] T033 [P] [US2] Implement header rendering (key/value rows) into panel output in `src/panel/renderer.rs`
- [ ] T034 [P] [US2] Implement binary-body placeholder ("Binary content (N bytes) — save to view") in `src/panel/renderer.rs`
- [ ] T035 [US2] Implement `ResponsePanelSession` (holds latest request/response, is_in_flight, last_error) in `src/panel/session.rs`
- [ ] T036 [US2] Wire `/send-request` output through `panel::render()` to produce `zed::SlashCommandOutput` (dedicated panel, not inline) in `src/lib.rs`
- [ ] T037 [US2] Add "Send Request" keybinding + CodeLens entry (default `Ctrl+Shift+R`) in `extension.toml` / `src/lib.rs`

**Checkpoint**: User Stories 1 AND 2 both work independently — native requests render into the dedicated panel.

---

## Phase 5: User Story 3 - Syntax-Highlighted Response Body with JSON Tree (Priority: P2)

**Goal**: Syntax-highlight bodies by Content-Type; JSON rendered as an indented, tree-like view (FR-007). Phase 3 renders structured/annotated JSON in the terminal panel (webview tree deferred per research.md).

**Independent Test**: Send to `application/json`, `text/xml`, `text/html`, and `text/plain` endpoints; bodies render with appropriate ANSI highlighting and no errors (quickstart scenario 1, 8).

### Tests for User Story 3 (written FIRST, fail before implementation)

- [ ] T038 [P] [US3] Unit test JSON body → ANSI-tagged structured output in `tests/unit/panel_renderer_test.rs`
- [ ] T039 [P] [US3] Unit test XML body → XML-highlighted output in `tests/unit/panel_renderer_test.rs`
- [ ] T040 [P] [US3] Unit test HTML body → HTML-highlighted output in `tests/unit/panel_renderer_test.rs`
- [ ] T041 [P] [US3] Unit test missing/unrecognized Content-Type → plain `Text` render, no error in `tests/unit/panel_renderer_test.rs`

### Implementation for User Story 3

- [ ] T042 [P] [US3] Implement JSON ANSI highlighter (keys, strings, numbers, booleans) with indentation in `src/panel/renderer.rs`
- [ ] T043 [P] [US3] Implement XML ANSI highlighter (tags vs text) in `src/panel/renderer.rs`
- [ ] T044 [P] [US3] Implement HTML ANSI highlighter (tags, attributes, text) in `src/panel/renderer.rs`
- [ ] T045 [US3] Implement `Content-Type` → `HttpResponseBodyKind` resolution (including `*+json`, `*+xml`) in `src/panel/renderer.rs`

**Checkpoint**: User Stories 1, 2, AND 3 work independently — bodies render syntax-highlighted by Content-Type.

---

## Phase 6: User Story 4 - Cancel In-Flight Requests (Priority: P2)

**Goal**: Abort an in-flight request within 1s (FR-008); graceful no-op when nothing is in flight (US4 scenario 2).

**Independent Test**: Send to a slow endpoint, trigger Cancel — "Request cancelled" within 1s; no-op when idle (quickstart scenario 10).

### Tests for User Story 4 (written FIRST, fail before implementation)

- [ ] T046 [P] [US4] Unit test cancel acknowledgement transitions session status to `Cancelled` in `tests/unit/panel_renderer_test.rs` / `tests/unit/config_test.rs`
- [ ] T047 [P] [US4] Integration test cancel on in-flight slow request surfaces "Request cancelled" in `tests/integration/native_execution_test.rs`

### Implementation for User Story 4

- [ ] T048 [P] [US4] Add `Cancel Request` command stub + no-op guard (no in-flight → graceful) in `src/lib.rs`
- [ ] T049 [US4] Track in-flight request handle on `ResponsePanelSession` for cancel dispatch in `src/panel/session.rs`
- [ ] T050 [US4] Wire `Ctrl+Shift+C` keybinding and cancel acknowledgement to session status in `extension.toml` / `src/lib.rs`

**Checkpoint**: User Stories 1-4 work independently — cancel is reliable and no-ops safely when idle.

---

## Phase 7: User Story 5 - Re-run Last Request via Keyboard (Priority: P3)

**Goal**: Re-send the exact last request (not the one under the cursor) via keybinding (FR-006, US5 scenarios 1-2).

**Independent Test**: Send a request, move cursor elsewhere, press Re-run — the previous request is re-sent (quickstart scenario 11).

### Tests for User Story 5 (written FIRST, fail before implementation)

- [ ] T051 [P] [US5] Unit test session re-run returns the previously stored request (ignores cursor) in `tests/unit/panel_renderer_test.rs` / `tests/unit/config_test.rs`

### Implementation for User Story 5

- [ ] T052 [P] [US5] Add `Re-run Last Request` command (`Ctrl+Shift+Enter`) that dispatches `session.request` in `src/lib.rs`
- [ ] T053 [US5] Ensure `ResponsePanelSession` retains `request` across cursor changes in `src/panel/session.rs`

**Checkpoint**: User Stories 1-5 work independently — re-run resends the stored last request.

---

## Phase 8: User Story 6 - Save Response Body to Disk (Priority: P3)

**Goal**: Save response body with Content-Type-derived extension and timestamp default filename (FR-009, US6 scenarios 1-2).

**Independent Test**: Send a request, Save — a file is written with the body and correct extension (`.json`/`.xml`/`.html`/`.txt`) (quickstart scenario 12).

### Tests for User Story 6 (written FIRST, fail before implementation)

- [ ] T054 [P] [US6] Unit test default filename includes response timestamp in `tests/unit/config_test.rs`
- [ ] T055 [P] [US6] Unit test extension derived from `HttpResponseBodyKind` (json→.json, xml→.xml, html→.html, text→.txt) in `tests/unit/panel_renderer_test.rs`

### Implementation for User Story 6

- [ ] T056 [P] [US6] Implement `Save Response` command writing body to disk (default `~/Downloads`) with timestamp filename + Content-Type extension in `src/panel/renderer.rs` / `src/lib.rs`
- [ ] T057 [US6] Wire `Ctrl+Shift+S` keybinding / panel button in `extension.toml` / `src/lib.rs`

**Checkpoint**: All user stories independently functional — save persists the response body to disk.

---

## Phase 9: Polish & Cross-Cutting Concerns

**Purpose**: Improvements affecting multiple user stories, guard rails, and documentation.

- [ ] T058 [P] [US3] Implement JSON nesting-depth 10 streaming render guard (perf: expand/collapse <100ms; Phase 3 indented view is O(n)) in `src/panel/renderer.rs`
- [ ] T059 [P] Implement truncation guard (`truncated = true` + warning suffix) for bodies exceeding `max_body_bytes` in `src/panel/renderer.rs`
- [ ] T060 [P] Implement concurrent-request independence (new request supersedes prior display only on completion) in `src/panel/session.rs`
- [ ] T061 [P] Add tls_verify toggle (default true; disabling shows security warning) in `src/config.rs`
- [ ] T062 Document ARCHITECTURE.md (native engine + panel + host-mediated `http_client`) per constitution "Docs or it didn't happen"
- [ ] T063 [P] Update README.md with feature overview and updated dependency note (no external tools required)
- [ ] T064 Update USAGE.md with native commands, keybindings, and config settings (`http.*`)
- [ ] T065 Update CHANGELOG.md with the feature entry
- [ ] T066 Run `quickstart.md` validation scenarios 1-12 and confirm `cargo test` green with ≥90% engine coverage (SC-006)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: No dependencies — can start immediately.
- **Foundational (Phase 2)**: Depends on Setup — BLOCKS all user stories.
- **User Stories (Phase 3+)**: All depend on Foundational (T011-T015, error model + conversion layer).
  - US1 (Phase 3) and US2 (Phase 4) can run in parallel after Foundational.
  - US3 (Phase 5) depends on US2's renderer entry point.
  - US4 (Phase 6) depends on US1's in-flight dispatch.
  - US5 (Phase 7) depends on US2's `ResponsePanelSession`.
  - US6 (Phase 8) depends on US2's renderer (uses `HttpResponseBodyKind`).
- **Polish (Phase 9)**: Depends on all desired user stories.

### User Story Dependencies

- **US1 (P1)**: After Foundational. No deps on other stories.
- **US2 (P1)**: After Foundational. Independent of US1 (engine vs. renderer) but benefits from integration.
- **US3 (P2)**: After Foundational; builds on US2 renderer.
- **US4 (P2)**: After Foundational; builds on US1 in-flight dispatch.
- **US5 (P3)**: After US2 (`ResponsePanelSession`).
- **US6 (P3)**: After US2 (`HttpResponseBodyKind`).

### Within Each User Story

- Tests written FIRST and observed FAIL before implementation (TDD mandate).
- Conversion/mapping models before services; services before command wiring.
- Story complete and independently tested before moving to next priority.

### Parallel Opportunities

- All `[P]` tasks within a phase run in parallel (different files, no interdependency).
- After Foundational, US1 and US2 may run in parallel.
- Within a phase, all tests marked `[P]` run together; all models/highlighters marked `[P]` run together.

---

## Parallel Example: User Story 2

```bash
# Launch tests for US2 together:
Task: "Unit test status-code → color mapping in tests/unit/panel_renderer_test.rs"
Task: "Unit test header key/value formatting in tests/unit/panel_renderer_test.rs"
Task: "Unit test response body dispatch by HttpResponseBodyKind in tests/unit/panel_renderer_test.rs"
Task: "Unit test render idempotency in tests/unit/panel_renderer_test.rs"

# Launch implementation [P] tasks together:
Task: "Extend HttpResponse with body_kind and truncated fields in src/response_formatter.rs"
Task: "Implement status-line ANSI color renderer in src/panel/renderer.rs"
Task: "Implement binary-body placeholder in src/panel/renderer.rs"
Task: "Implement ResponsePanelSession in src/panel/session.rs"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Complete Phase 1: Setup.
2. Complete Phase 2: Foundational (error model + conversion layer).
3. Complete Phase 3: User Story 1 (native execution).
4. **STOP and VALIDATE**: Test US1 independently (quickstart scenarios 1, 3, 4, 8).
5. Deploy/demo if ready — native requests work with zero CLI tools.

### Incremental Delivery

1. Setup + Foundational → foundation ready.
2. Add US1 (native engine) → test → deploy (MVP!).
3. Add US2 (panel) → test → deploy.
4. Add US3 (highlighting) → test → deploy.
5. Add US4 (cancel) → test → deploy.
6. Add US5 (re-run) → test → deploy.
7. Add US6 (save) → test → deploy.

### Parallel Team Strategy

- Team completes Setup + Foundational together.
- Developer A: US1 (native engine), Developer B: US2 (panel).
- Then CS3 (highlight), US4 (cancel) in parallel; then US5 (re-run), US6 (save) in parallel.

---

## Notes

- `[P]` tasks = different files, no dependencies.
- `[Story]` label maps task to its user story for traceability.
- Tests MUST fail before implementation (TDD mandate, constitution).
- `HttpResponseBodyKind`, error mapping, and `EngineConfig` are defined in `data-model.md` and `contracts/`.
- Panel and engine approach documented in `research.md` — use `zed_extension_api::http_client::fetch()`, NO `reqwest`/`tokio`.
- Commit after each task or logical group.
- Stop at any checkpoint to validate the story independently.

---

## Phase 10: Convergence

- [ ] T067 Create `tests/integration/native_execution_test.rs` with an end-to-end native GET against `https://httpbin.org/get`, asserting `Completed` status, non-empty response body, and `200/OK` best-effort status per T019 (missing)
- [ ] T068 Create `.github/workflows/ci.yml` enforcing `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` for all targets, satisfying the constitution 90% coverage rule / SC-006 per T006 (missing)
- [ ] T069 Document the host-mediated timeout boundary: add a note in `ARCHITECTURE.md` and `CHANGELOG.md` that `http.timeoutMs` is wired into config but the 0.1.0 host `http_client::fetch()` exposes no per-request timeout field, and confirm the runtime still maps raw timeout errors to `TimeoutError` per FR-011 (partial)

---
