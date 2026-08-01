# Implementation Plan: Enhanced Language Support & Multi-Request Management

**Branch**: `002-enhanced-language-support` | **Date**: 2026-07-31 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/002-enhanced-language-support/spec.md`

## Summary

Enhance the Zed REST Client extension with first-class `.http` file editing support: syntax highlighting via Tree-sitter grammar, multi-request file parsing with `###` delimiters, cursor-aware request execution, intelligent autocompletion via LSP, and file formatting via external formatter. Builds on Phase 1's data model and parsing infrastructure to make `.http`/`.rest` files a full-featured editing experience in Zed.

## Technical Context

**Language/Version**: Rust 1.75+ (Zed extension requirement, WASM compilation target)

**Primary Dependencies**: `zed_extension_api` 0.1, `serde` 1.0, `serde_json` 1.0, `anyhow` 1.0, `thiserror` 1.0 (existing). New external dependencies: `rest-nvim/tree-sitter-http` (grammar), `kulala-ls` (LSP, optional), `kulala-fmt` (formatter, optional). Existing httpYac dependency from Phase 1.

**Storage**: N/A (all state is in-memory; no persistence needed for Phase 2)

**Testing**: `cargo test` with existing 36 unit tests; new tests for `parse_file()`, completion type definitions, cursor position edge cases

**Target Platform**: Zed editor (WASM extension + native tools on PATH)

**Project Type**: Zed editor extension (desktop editor plugin)

**Performance Goals**: File parsing <100ms for files up to 500 lines; syntax highlighting responsive at typing speed; completion suggestions within 500ms of keystroke

**Constraints**: WASM sandbox restricts extension code to `zed_extension_api` surface; grammar is compiled to WASM and loaded by Zed; LSP and formatter run as external processes; no native binary bundling

**Scale/Scope**: Single-developer tool; files typically <1,000 lines with <100 request blocks; response bodies up to 10MB from Phase 1

## Constitution Check

_GATE: Must pass before Phase 0 research. Re-check after Phase 1 design._

### Spec-First Execution

- **CONSTITUTION REQUIREMENT**: All request logic must be derivable from or verifiable against an OpenAPI specification
- **PLAN STATUS**: ⚠️ POTENTIAL VIOLATION (carried from Phase 1) — This feature focuses on editor experience (highlighting, completion, formatting) rather than request execution. Request execution continues to delegate to httpYac without OpenAPI validation.
- **MITIGATION**: Same as Phase 1 — transitional architecture. Execution path unchanged from Phase 1. OpenAPI integration is a future feature.

### Native Zed Integration

- **CONSTITUTION REQUIREMENT**: Prioritize native Rust execution over delegating to external CLIs
- **PLAN STATUS**: ⚠️ PARTIAL COMPLIANCE — Syntax highlighting uses native Tree-sitter (compiled to WASM, runs in Zed). Autocompletion uses LSP (standard Zed pattern). Formatting delegates to external CLI. Request execution still delegates to httpYac.
- **MITIGATION**: Grammar and LSP integration are Zed-native patterns. Formatter delegation is a Zed core feature (not extension-controlled). The only remaining external dependency for core functionality is httpYac, carried from Phase 1.
- **NEW VIOLATION**: `kulala-fmt` requires a stdin wrapper script because it doesn't support pipe-based formatting natively.

### Zero-Compromise Quality

- **CONSTITUTION REQUIREMENT**: 90% test coverage, comprehensive error handling, documentation updates
- **PLAN STATUS**: ✅ COMPLIANT — All new parsing code will have TDD tests (per constitution). Grammar queries are declarative and tested by visual inspection. LSP integration tests will verify graceful fallback when `kulala-ls` is missing. Documentation updates (README, USAGE, ARCHITECTURE, CHANGELOG) are mandatory per "Docs or it didn't happen" policy.
- **IMPLEMENTATION**: Must write failing tests before production code per TDD mandate. All tests from Phase 1 must continue to pass.

## Project Structure

### Documentation (this feature)

```text
specs/002-enhanced-language-support/
├── plan.md              # This file (/speckit.plan command output)
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/           # Phase 1 output
└── tasks.md             # Phase 2 output (/speckit.tasks command - NOT created by /speckit.plan)
```

### Source Code (repository root)

```text
# Zed Extension Structure
src/
├── lib.rs                  # Extension registration + LSP command (REWRITTEN)
├── main.rs                 # Entry point shim (unchanged)
├── request_parser.rs       # HTTP request parsing + new parse_file() (ENHANCED)
├── executor.rs             # External tool delegation (unchanged)
├── response_formatter.rs   # Response display formatting (unchanged)
└── error_handler.rs        # Error types and messages (likely unchanged)

tests/
├── mod.rs                  # Test module declarations (unchanged)
├── unit/
│   ├── mod.rs              # Unit test module (unchanged)
│   ├── request_parser_test.rs  # Add parse_file tests (ENHANCED)
│   ├── error_handler_test.rs   # (unchanged)
│   ├── main_test.rs            # (unchanged)
│   └── response_formatter_test.rs  # (unchanged)
├── integration/
│   └── mod.rs              # (unchanged)
└── contract/
    └── mod.rs              # (unchanged)

languages/
└── http/
    ├── config.toml         # Language configuration + grammar field (NEW, replaces http.toml)
    ├── highlights.scm      # Tree-sitter query for syntax highlighting (REWRITTEN)
    ├── injections.scm      # Embedded language injection for JSON/XML (NEW)
    └── brackets.scm        # Bracket matching (NEW, optional)

scripts/
└── kulala-fmt-stdin        # Wrapper script for stdin-based formatting (NEW)

extension.toml              # Extension manifest (ENHANCED: grammar + LSP entries)
Cargo.toml                  # Dependencies (unchanged)
```

**Structure Decision**: Standard Zed extension structure with modular Rust components. New language definition files replace the Phase 1 placeholder. Grammar and highlighting are declarative (no Rust code). LSP integration uses a thin Rust shim. The parser module gains `parse_file()` but architecture remains unchanged.

## Complexity Tracking

> **Fill ONLY if Constitution Check has violations that must be justified**

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| External tool delegation (httpYac) | Carried from Phase 1; foundational execution capability | Native Rust HTTP client would require significant development time; transitional approach delivers value faster |
| External formatter (kulala-fmt with wrapper) | No stdin support in kulala-fmt; wrapper script bridges the gap | Could skip formatting entirely, but it's a user-requested feature that improves editing experience |
| OpenAPI spec validation not enforced | Carried from Phase 1; focuses on editor experience | OpenAPI integration is planned for a future feature; adding it now would delay delivery |
