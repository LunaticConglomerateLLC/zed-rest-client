# Zed REST Client (Spec-Kit Edition) Constitution

## Core Principles

### Spec-First Execution

All request logic MUST be derivable from or verifiable against an OpenAPI specification. No ad-hoc HTTP requests may be introduced without corresponding spec coverage. This principle ensures that every endpoint, parameter, and response schema is documented and validated through the canonical OpenAPI definition.

**Rationale**: Spec-driven development enables automated testing, guarantees API contract adherence, and provides living documentation that stays synchronized with implementation. The extension MUST validate requests against the OpenAPI spec before execution.

### Native Zed Integration

Prioritize native Rust execution over delegating to external CLIs. Tools like httpYac and kulala_cli are transitional only; the long-term architecture MUST implement HTTP parsing, variable substitution, and request execution directly in Rust with Zed's extension APIs.

**Rationale**: Native integration provides performance, reliability, and deep editor integration that external processes cannot match. The extension MUST leverage Zed's API for seamless workflow with `.specify/` directory awareness and `/speckit.implement` execution.

### Zero-Compromise Quality

Reliability, testability, and documentation are essential as the code itself. Every feature MUST include comprehensive tests, documentation updates, and error handling. No shortcuts or temporary workarounds are acceptable in production code.

**Rationale**: Quality is not optional—it is a foundational pillar. The extension serves developers who depend on accurate, predictable behavior for API testing. Comprehensive testing and documentation prevent regressions and enable long-term maintainability.

## Quality Standards

### The 90% Rule (Coverage Threshold)

Mandate a minimum of 90% test coverage across all Rust code (unit + integration). The CI/CD pipeline MUST automatically compute coverage via `tarpaulin` or `cargo-llvm-cov` and MUST fail the build if coverage drops below 90%.

**Rationale**: High coverage ensures that critical paths are tested, reduces regression risk, and provides confidence in refactoring. The 90% threshold balances thoroughness with practicality while maintaining quality standards.

### Regression Testing

Every bug fix MUST include a regression test that explicitly fails without the fix. Maintain a "Regression Test Suite" that runs on every PR and nightly build. Any regression test failure automatically blocks the merge and triggers a priority-0 incident review.

**Rationale**: Regression tests prevent recurrence of known issues. The priority-0 incident review ensures that regressions are treated as critical failures that demand immediate attention.

### Testing Scope

Tests MUST cover HTTP parsing, variable substitution, authentication flows, OpenAPI schema validation, and Zed extension API bindings. Each component MUST have corresponding unit tests, and integration tests MUST verify end-to-end workflows.

**Rationale**: Comprehensive scope ensures that all critical functionality is verified, from low-level parsing to high-level editor integration. This prevents bugs in any layer of the system.

### Test-Driven Development (TDD) Mandate

All production code changes — new features, bug fixes, and refactors — MUST follow the Red-Green-Refactor cycle: a failing test that specifies the intended behavior MUST be written and observed to fail BEFORE the production code is written or modified. The CI pipeline MUST reject any PR that adds or modifies production code without a corresponding failing-first test. Non-production artifacts (formatting configs, syntax highlight queries, extension manifests, documentation) are exempt from the test-first ordering requirement, though they remain subject to other quality gates.

**Rationale**: Test-first development forces precise specification of behavior before implementation, producing verifiable, regression-resistant code. Enforcing the cycle in CI makes the mandate objective and auditable rather than aspirational, and it directly upholds the Zero-Compromise Quality principle. Red-Green-Refactor also keeps the 90% coverage threshold meaningful, because coverage is achieved by intent-driven tests rather than retrofitted ones.

## Documentation (Living Documentation)

### "Docs or it didn't happen" Policy

No feature, refactor, or bug fix is considered complete unless accompanied by a documentation update in the same PR. Documentation is a first-class deliverable, not an afterthought.

**Rationale**: Documentation ensures that users can effectively use the extension and that contributors understand the architecture. The policy prevents documentation drift and keeps docs synchronized with code changes.

### Mandatory Documents

The following documents MUST always be up-to-date with the `main` branch:

- **README.md**: Project purpose, installation, quick-start, and feature comparison with VSCode REST Client
- **USAGE.md**: Detailed usage instructions with concrete examples (environment variables, authentication, OpenAPI integration)
- **CONTRIBUTING.md**: Development setup, test execution, coverage commands, CI/CD explanation, and PR submission guidelines
- **ARCHITECTURE.md**: High-level design, module responsibilities, and extension API interaction points (updated for any structural change)
- **CHANGELOG.md**: Automatically generated (see Release section), but MUST be committed and human-readable

**Rationale**: These documents provide comprehensive guidance for users and contributors, reducing support burden and enabling effective onboarding.

### CI Enforcement

The CI pipeline MUST include a check that verifies documentation files have been modified for any PR that contains code changes (excluding trivial dependency bumps).

**Rationale**: Automated enforcement ensures that documentation stays current with code changes, preventing the "docs or it didn't happen" policy from being ignored.

## Development Workflow

### Code Style

Enforce `rustfmt` with project-wide defaults. CI MUST reject unformatted code.

**Rationale**: Consistent formatting improves readability and reduces cognitive load. CI enforcement ensures that no unformatted code enters the repository.

### Linting

Enforce `clippy` with `-D warnings`. No warnings are allowed in `main`.

**Rationale**: Clippy catches common Rust mistakes and encourages idiomatic code. The `-D warnings` flag treats warnings as errors, ensuring high code quality.

### PR Review Requirements

At least 1 approval from a core maintainer. PRs MUST be squashed and merged using the Conventional Commit format.

**Rationale**: Core maintainer approval ensures that changes align with project goals. Squashing keeps history clean, and Conventional Commits enables automated release management.

### Security

No plaintext secrets in code. Use environment variables or Zed's secret storage for credentials. Dependency scanning (e.g., `cargo audit`) MUST pass in CI.

**Rationale**: Secrets must never be committed to prevent security breaches. Dependency scanning identifies vulnerabilities before they enter production.

## Release & Versioning

### Commit Standard

Enforce the **Conventional Commits 1.0.0** specification (Angular convention) for all commit messages:

- `feat:` → triggers a MINOR release
- `fix:` → triggers a PATCH release
- `BREAKING CHANGE:` triggers a MAJOR release
- `docs:`, `chore:`, `test:`, `refactor:` → no version bump (or PATCH if critical)

**Rationale**: Conventional Commits enable automated versioning and release note generation. The semantic mapping ensures that version numbers reflect the nature of changes.

### Versioning

Strictly adhere to **Semantic Versioning 2.0.0**.

**Rationale**: Semantic versioning provides clear expectations about compatibility and helps users understand the impact of upgrades.

### Release Automation (Mandatory)

The CI pipeline (GitHub Actions) MUST implement **`google-release-please`** to:

- Automatically determine the next version based on commit history
- Generate and maintain a human-readable `CHANGELOG.md`
- Create a "Release PR" that consolidates all version bumps and release notes
- Upon merging the Release PR, automatically create a Git tag and a GitHub Release with the compiled `.wasm` / Zed extension bundle attached

**Rationale**: Automation reduces manual error, ensures consistent releases, and provides predictable release cadence. The Release PR allows review before publication.

### Pre-release Checks

Before any Release PR is approved, CI MUST run:

- Full test suite (including 90% coverage check)
- TDD compliance check (no production code changes without a corresponding failing-first test)
- `cargo clippy -- -D warnings`
- `cargo fmt --check`
- `cargo audit` (security dependency scan)

**Rationale**: These checks ensure that releases meet quality and security standards. The 90% coverage requirement prevents regressions, TDD compliance guarantees intent-driven test coverage, and security scanning identifies vulnerabilities.

## Governance

### Amendment Procedure

This constitution supersedes all other practices. Amendments require documentation, approval, and migration plan. All PRs/reviews MUST verify compliance. Complexity MUST be justified.

**Rationale**: The constitution provides the ultimate authority for project decisions. The amendment procedure ensures that changes are deliberate and well-considered.

### Compliance Review

All contributions MUST align with this constitution. Non-compliant code or processes MUST be rejected or corrected before merge.

**Rationale**: Compliance review ensures that the project maintains its standards and quality over time.

**Version**: 1.0.1 | **Ratified**: 2026-07-26 | **Last Amended**: 2026-07-27
