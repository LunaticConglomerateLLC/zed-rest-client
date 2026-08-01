# Implementation Plan: Basic HTTP Request Execution

**Branch**: `001-basic-http-request-execution` | **Date**: 2026-07-27 | **Spec**: spec.md

**Input**: Feature specification from `/specs/001-basic-http-request-execution/spec.md`

## Summary

Develop a Zed extension that enables developers to execute HTTP requests directly from `.http` files by parsing request blocks, delegating execution to external HTTP tools (httpYac/kulala_cli), and displaying responses in the terminal panel. The system will support common HTTP methods (GET, POST, PUT, DELETE, PATCH) with custom headers and provide clear error messages for request failures.

## Technical Context

**Language/Version**: Rust 1.75+ (Zed extension requirement)

**Primary Dependencies**: reqwest (v0.13), tokio (v1.x), serde (v1.0), anyhow (v1.0), httpYac (external tool)

**Storage**: N/A (request/response data is transient, displayed in terminal only)

**Testing**: cargo test + custom Zed extension testing approach

**Target Platform**: Zed editor (native extensions) with potential WASM support

**Project Type**: Zed editor extension (desktop editor plugin)

**Performance Goals**: Response display within 2 seconds for simple GET requests under normal network conditions

**Constraints**: Extension must integrate with Zed's extension API, rely on external CLI tools for HTTP execution, handle text-based response bodies (JSON, XML, HTML, plain text)

**Scale/Scope**: Single developer tool, supporting multiple concurrent requests, processing response bodies up to 10MB

## Constitution Check

_GATE: Must pass before Phase 0 research. Re-check after Phase 1 design._

### Spec-First Execution

- **CONSTITUTION REQUIREMENT**: All request logic must be derivable from or verifiable against an OpenAPI specification
- **PLAN STATUS**: ⚠️ POTENTIAL VIOLATION - The spec describes executing HTTP requests from `.http` files without explicit OpenAPI spec validation
- **MITIGATION**: This Phase 1 feature focuses on basic request execution as a foundational capability. OpenAPI spec integration should be planned as a follow-up feature to ensure full constitution compliance. The current implementation will still support OpenAPI specs when they are present, but will not reject requests without spec coverage in this MVP phase.

### Native Zed Integration

- **CONSTITUTION REQUIREMENT**: Prioritize native Rust execution over delegating to external CLIs; httpYac/kulala_cli are transitional only
- **PLAN STATUS**: ⚠️ POTENTIAL VIOLATION - The spec explicitly delegates HTTP execution to external tools (httpYac/kulala_cli) via Zed tasks
- **MITIGATION**: This is an intentional transitional architecture to deliver the foundational capability quickly while native Rust execution is developed in parallel. The implementation should be structured to allow easy replacement of the external tool delegation with native Rust execution in future phases without changing the user-facing API.

### Zero-Compromise Quality

- **CONSTITUTION REQUIREMENT**: 90% test coverage, comprehensive error handling, documentation updates
- **PLAN STATUS**: ✅ COMPLIANT - The spec includes clear success criteria, error handling requirements, and acceptance scenarios that will drive comprehensive testing and documentation
- **IMPLEMENTATION**: Must ensure all acceptance scenarios have corresponding tests and documentation is updated as part of this feature

## Project Structure

### Documentation (this feature)

```text
specs/001-basic-http-request-execution/
├── plan.md              # This file (/speckit-plan command output)
├── research.md          # Phase 0 output (/speckit-plan command)
├── data-model.md        # Phase 1 output (/speckit-plan command)
├── quickstart.md        # Phase 1 output (/speckit-plan command)
├── contracts/           # Phase 1 output (/speckit-plan command)
└── tasks.md             # Phase 2 output (/speckit-tasks command - NOT created by /speckit-plan)
```

### Source Code (repository root)

```text
# Zed Extension Structure (DEFAULT for Zed extensions)
src/
├── main.rs              # Extension entry point and command registration
├── request_parser.rs    # HTTP request block parsing logic
├── executor.rs          # External tool delegation and task execution
├── response_formatter.rs # Response display formatting
└── error_handler.rs     # Error message generation and display

tests/
├── contract/            # Contract tests for HTTP parsing and execution
├── integration/         # End-to-end tests with real HTTP requests
└── unit/                # Unit tests for individual components

extension_config/        # Zed extension configuration
├── task_templates/      # Task templates for external HTTP tool execution
└── schemas/             # Request/response schemas if applicable

docs/
├── README.md            # Project overview and quick-start
├── USAGE.md             # Detailed usage instructions
├── CONTRIBUTING.md      # Development setup and guidelines
└── ARCHITECTURE.md      # High-level design and extension API interaction
```

**Structure Decision**: Standard Zed extension structure with modular Rust components for parsing, execution, and display. The structure prioritizes native Rust implementation where possible while allowing external tool delegation for HTTP execution as specified in the feature requirements.

## Complexity Tracking

> **Fill ONLY if Constitution Check has violations that must be justified**

| Violation                                       | Why Needed                                                                                                | Simpler Alternative Rejected Because                                                                                                                                                                                                    |
| ----------------------------------------------- | --------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| External tool delegation (httpYac/kulala_cli)   | Provides immediate HTTP execution capability without developing full native Rust HTTP client from scratch | Native Rust implementation would require significant development time to match the feature completeness of established HTTP tools; transitional approach allows delivering value faster while native execution is developed in parallel |
| OpenAPI spec validation not enforced in Phase 1 | Focuses on foundational request execution capability before adding spec-driven validation                 | Adding OpenAPI validation in Phase 1 would delay delivery of basic functionality and complicate the initial implementation; spec validation can be added as an enhancement without breaking existing functionality                      |
