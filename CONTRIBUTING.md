# Contributing

Development setup, workflow, and guidelines for the zed-rest-client Zed extension.

## Prerequisites

- Rust 1.75+ with `wasm32-unknown-unknown` target: `rustup target add wasm32-unknown-unknown`
- Node.js (for `ku-lala-ls`, `httpyac`, `kulala-fmt` — optional for development)

## Development Setup

```bash
git clone <repo-url>
cd zed-rest-client
cargo build
```

## Running Tests

```bash
# Run all tests
cargo test

# Run only a specific test module
cargo test --test mod unit::request_parser_test

# Run with backtrace on failure
RUST_BACKTRACE=1 cargo test
```

## Code Coverage

```bash
# Install coverage tool (choose one)
cargo install cargo-llvm-cov
# OR
cargo install cargo-tarpaulin

# Generate coverage report
cargo llvm-cov --html
# OR
cargo tarpaulin --out Html

# CI requires >= 90% coverage
```

## Linting & Formatting

```bash
# Clippy (warnings are errors)
cargo clippy

# Formatting
cargo fmt --check

# Auto-fix formatting
cargo fmt
```

## CI/CD Pipeline

GitHub Actions runs on every PR:

1. `cargo test` — all tests must pass
2. `cargo clippy -- -D warnings` — no clippy warnings
3. `cargo fmt --check` — no formatting issues
4. `cargo llvm-cov --fail-under-lines 90` — 90%+ test coverage
5. TDD compliance — no production code changes without failing-first tests
6. `cargo audit` — no known security vulnerabilities
7. Documentation check — mandatory docs updated with code changes

## PR Submission Guidelines

1. **Branch**: Create a feature branch from `main`
2. **TDD**: Write failing tests first, implement, refactor
3. **Tests**: All existing tests must pass; add new tests for new code
4. **Coverage**: Maintain 90%+ line coverage
5. **Lint**: `cargo clippy` must pass with zero warnings
6. **Format**: `cargo fmt` must pass with no changes needed
7. **Docs**: Update README, USAGE, ARCHITECTURE, CHANGELOG as appropriate
8. **Commits**: Follow Conventional Commits format (`feat:`, `fix:`, `docs:`, etc.)
9. **PR Description**: Link to the feature spec, summarize changes, note any breaking changes
10. **Review**: At least 1 core maintainer approval required

## Commit Convention

This project follows [Conventional Commits 1.0.0](https://www.conventionalcommits.org/):

- `feat:` — new feature (MINOR version bump)
- `fix:` — bug fix (PATCH version bump)
- `BREAKING CHANGE:` — incompatible API change (MAJOR version bump)
- `docs:`, `chore:`, `test:`, `refactor:` — no version bump

## Project Structure

```
src/
├── lib.rs                  # Extension registration, LSP, slash commands, panel session
├── main.rs                 # Thin entry point (not used in WASM)
├── request_parser.rs       # HTTP request parsing, cursor mapping
├── executor.rs             # RequestExecution (native engine or CLI fallback)
├── response_formatter.rs   # Terminal output formatting
├── error_handler.rs        # Error types and messages
├── config.rs               # EngineConfig / PanelConfig runtime settings
├── http/                   # Native HTTP execution engine
│   ├── mod.rs
│   ├── client.rs           # NativeHttpRequest → zed http_client::HttpRequest
│   ├── executor.rs         # fetch(), truncation, content-type → kind
│   └── error.rs            # classify() host-error → ExecutionError
└── panel/                  # Response viewer
    ├── mod.rs
    ├── renderer.rs         # HttpResponseBodyKind, ANSI highlighters, render()
    ├── assets.rs           # ANSI color constants
    └── session.rs          # ResponsePanelSession (persistible)

tests/
├── mod.rs
├── unit/                   # Unit tests by module
├── integration/            # End-to-end integration tests
└── contract/               # Contract tests (spec-compliance)

languages/http/             # Tree-sitter grammar + highlighting queries
scripts/                    # Utility scripts (kula-fmt wrapper)
specs/                      # Feature specifications (Spec-Kit)
```

## Architecture Decision Records

See [ARCHITECTURE.md](./ARCHITECTURE.md) for high-level design, module responsibilities, and key technical decisions including:

- Why tool delegation over native HTTP client
- Why `kulala-fmt` wrapper over native formatting API
- How Tree-sitter grammar compiles to WASM
- How cursor-aware execution resolves requests

## Getting Help

- Open an issue for bugs, feature requests, or questions
- See [README.md](./README.md) for feature overview and [USAGE.md](./USAGE.md) for detailed instructions