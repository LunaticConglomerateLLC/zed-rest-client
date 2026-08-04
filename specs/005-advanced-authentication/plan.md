# Implementation Plan: Advanced Authentication (Digest, SSL Certs, AWS SigV4, Azure AD)

**Branch**: `005-advanced-authentication` | **Date**: 2026-08-03 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/005-advanced-authentication/spec.md`

## Summary

Deliver four advanced authentication schemes as native Rust auth providers inside the extension, all integrating with the Feature 3 native HTTP engine and the Feature 4 variables engine: **Digest auth** (RFC 7616, `qop="auth"` + `algorithm="MD5"` baseline, `WWW-Authenticate` challenge interception with one automatic retry, per-credentials `nc` counter and fresh `cnonce`); **SSL client certificates** (mutual TLS — `@cert`/`@cert-pass` directives, PKCS#12 `.pfx`/`.p12` and PEM `.crt`+`.key` identity loading with passphrases resolved via variables, never hardcoded or logged); **AWS Signature v4 signing** (`@aws-sign-v4` region/service, `x-amz-date`/`Authorization`/`x-amz-security-token` headers, full canonical-request construction, payload hash from the actual body bytes, credential resolution inline → `AWS_*` env → `~/.aws/credentials`); and **Azure AD / Microsoft Identity Platform client-credentials** (`@azure-ad` tenant/client_id/client_secret, token fetch from `login.microsoftonline.com`, in-memory per-session token cache keyed by tenant+client). All four implement one extensible `AuthProvider` seam extracted above the Feature 4 auth logic (FR-010), with a `CredentialRedactor` boundary so zero raw secrets reach logs (FR-012).

**Host-API findings (research deviations)**: (1) `zed_extension_api` 0.1.0's `http-response` carries **no status code** in any released version — Digest challenge detection keys off the `WWW-Authenticate` response header, and success is asserted via the response body in tests, not a synthetic status; (2) the host `fetch()` exposes **no TLS configuration surface**, so SSL client certificates deliver directive parsing, identity loading (via the new `pem` + `pkcs12` crates, RustCrypto), passphrase-by-variable, validation, and redaction now, with the engine TLS-attach point held as a documented dormant seam until a host TLS API exists; (3) worktree file access cannot reach `~/.aws/credentials`, so the shared file is read via `std::fs` from the extension's CWD (`register_extension!` chdirs to `$PWD`); (4) the 0.1.0 `KeyValueStore` remains off-contract, so the Azure token cache is in-memory per session only. These are the four documented scope deviations in the Constitution Check.

## Technical Context

**Language/Version**: Rust 2021 (crate edition; `wasm32-wasip1` WASM compilation target as required by Zed extensions) — unchanged from Features 001–004.

**Primary Dependencies**:
- `zed_extension_api` 0.1 (existing) — `http_client::fetch()` for dispatch and for the Azure token endpoint call; `LspSettings::for_worktree("zed-rest-client")` for settings.
- `serde` 1.0 + `serde_json` 1.0 (existing) — Azure token-response JSON (and null-safe) parsing; SigV4/AWS credential-file structure where JSON-applicable.
- `chrono` 0.4 (existing) — `X-Amz-Date` (UTC `%Y%m%dT%H%M%SZ`) and scope-date generation, digest-adjacent timestamps.
- **NEW — pure-Rust WASM-safe crypto/parse crates** (all `cargo add --dry-run` verified): `md-5` v0.11 (Digest `response` hash), `sha2` v0.11 (SigV4 canonical/payload/derived-key hashes), `hmac` v0.13 (SigV4 HMAC-SHA256 signing key), `sha1` v0.11 (SigV4 AWS service-name hash), `pem` v4.0 (PEM block parsing), `pkcs12` v0.1 (RustCrypto PKCS#12 decode; NOT the unstable 0.2.x `-pre`). Each is `no_std`-clean and compiles to `wasm32-wasip1`.

**Storage**: No persistent storage. AWS credentials come from user files already on disk (`~/.aws/credentials`) read at resolution time; the Azure access token lives only in the extension's in-memory per-session cache; certificate identities are loaded from user-specified paths at request time and held transiently. Nothing is written by the extension.

**Testing**: `cargo test` — new `auth/` module test suites (digest challenge vectors incl. RFC 7616 reference values; cnonce/nc monotonicity; PKCS#12 + PEM identity parsing against fixture files; SigV4 against AWS documented test vectors for s3/execute-api/dynamodb; Azure mock OAuth2 token endpoint flow incl. cache-hit/expiry/re-fetch; redaction assertions) plus red (TDD) failing-first tests per task. Existing 13 unit modules must stay green. Coverage ≥90% for the new module per SC-005 / 90% Rule (CI gate: `cargo llvm-cov --all-targets --fail-under-lines 90`).

**Target Platform**: Zed editor (WASM extension); mutual-TLS attach pending host capability (dormant seam). Manual acceptance for Digest/Azure against live endpoints only when reachable; otherwise local mocks per spec assumptions.

**Project Type**: Zed editor extension (desktop editor plugin).

**Performance Goals**: Zero measurable impact on the request hot path for unauth-ed/built-in-auth requests; per-scheme overhead only when the directive is present: digest hashing per (re)challenge <1ms, SigV4 full sign <2ms, Azure token fetch only on cache miss. Challenge flow adds at most one extra round-trip (spec SC-001: two round-trips total).

**Constraints**:
- WASM sandbox: no OS threads/raw sockets/process spawn; every side effect flows through `zed_extension_api` host callouts (or the documented `std::fs` credential-file read from the extension CWD).
- **No HTTP status code** in `http-response` (any host version) — protocol-level interception (Digest 401) must be keyed on response headers; never synthesize or trust a tunneled status.
- **No TLS/cert configuration surface** on `fetch()` (0.1.0) — client-cert attach is a dormant seam; cert features deliver parse/load/validate/redact with blocked-execution errors (FR-005 honored to the host's limit).
- Digest baseline: `qop="auth"` + `algorithm="MD5"`; unsupported algorithm/qop → `UnsupportedDigestChallenge` (never a malformed header); max one automatic retry per challenge; per-credentials `nc` per nonce.
- SigV4 payload hash always computed from actual body bytes (`Option<Vec<u8>>`); signing never logs key material; no live-AWS dependency in CI (test vectors/mock validator).
- Azure: cache keys `(tenant, client_id)`; conservative default expiry when `expires_in` absent; secret never logged.
- Credential redaction (FR-012) is enforced at the single `CredentialRedactor` boundary and asserted by tests (SC-006).

**Scale/Scope**: Single-developer tool; one or a few API targets; digest/aws/azure each have one provider instance per configured request block; token cache holds a handful of entries.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

*RE-CHECK (post-Phase-1 design): ✅ GATE PASSES.* Phase 1 artifacts (research.md, data-model.md, contracts/, quickstart.md) confirm all mitigations: the eight host-API/crypto unknowns resolved with documented deviations (status-less digest detection, dormant cert-attach seam, `std::fs` credential-file read, in-memory Azure cache) are justified in Complexity Tracking, and no new constitution violation was introduced. Native-Integration, Quality, TDD, Living-Documentation, and Security statuses verified against the concrete design.

### Spec-First Execution

- **CONSTITUTION REQUIREMENT**: All request logic must be derivable from or verifiable against an OpenAPI specification
- **PLAN STATUS**: ⚠️ POTENTIAL VIOLATION (carried from Features 001–004) — this feature adds authentication schemes, not OpenAPI validation
- **MITIGATION**: Authentication is signature/standard-driven (RFC 7616, AWS SigV4, OAuth 2.0) and applied as a decoration layer over the existing spec-derived request model; it does not change URL/method/header semantics of the parsed request. Signatures and challenges are verified against published test vectors (RFC/AWS), satisfying "verifiable against a specification" for the standards that are canonical here. When OpenAPI integration lands, auth remains spec-agnostic and slots behind the request-execution interception point.

### Native Zed Integration

- **CONSTITUTION REQUIREMENT**: Prioritize native Rust execution over delegating to external CLIs
- **PLAN STATUS**: ✅ COMPLIANT — every capability is Rust inside the extension: directive parsing, digest hashing (md-5), SigV4 canonical-request construction (sha2/hmac), PKCS#12/PEM identity decoding (pkcs12/pem), Azure token fetch via `http_client::fetch()`. No CLI (`openssl`, `aws`, `curl`) is required or spawned; cert attach waits for a host TLS API rather than shelling out.

### Zero-Compromise Quality

- **CONSTITUTION REQUIREMENT**: 90% test coverage, comprehensive error handling, documentation updates, TDD mandate
- **PLAN STATUS**: ✅ COMPLIANT — every scheme failure path gets a dedicated error variant and test (unsupported digest challenge, stale nonce re-challenge, bad cert/passphrase, unresolvable AWS keys, expired-token re-fetch); each module ≥90% per SC-005; all four living-doc files updated in T10.

### Test-Driven Development (TDD) Mandate

- **CONSTITUTION REQUIREMENT**: Red-Green-Refactor for all production code
- **PLAN STATUS**: ✅ COMPLIANT — T2–T7 each begin with a failing-first test observed to fail before production changes (RFC 7616 vectors, AWS SigV4 vectors, cert fixture handshakes/load failures, mock token cache flows). Non-production artifacts (directives docs, extension.toml, CHANGELOG) are exempt per the constitution.

### Security

- **CONSTITUTION REQUIREMENT**: No plaintext secrets; credentials via env vars or Zed secret storage; `cargo audit` in CI
- **PLAN STATUS**: ⚠️ MITIGATED — credentials, passphrases, tokens, and signatures exist only transiently inside request/token-fetch materialization and are filtered by the `CredentialRedactor` log boundary (asserted by tests, SC-006); they are never written to disk by the extension (the read-only `~/.aws/credentials` consumption follows AWS's own plaintext convention). `cargo audit` continues to gate CI, now covering the new crypto/parse crates. Encrypted credential storage remains out of scope per the spec.

### Living Documentation

- **CONSTITUTION REQUIREMENT**: README/USAGE/ARCHITECTURE/CHANGELOG current in the same PR
- **PLAN STATUS**: ✅ COMPLIANT — explicitly scheduled as T10 with a working `.http` example per method and DoD per file.

## Project Structure

### Documentation (this feature)

```text
specs/005-advanced-authentication/
├── plan.md              # This file (/speckit.plan command output)
├── research.md          # Phase 0 output (host-API + crypto findings)
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/           # Phase 1 output (auth.providers.md, digest.md, client-certs.md, aws-sigv4.md, azure-ad.md, credential-redaction.md)
└── tasks.md             # Phase 2 output (/speckit.tasks command - NOT created by /speckit.plan)
```

### Source Code (repository root)

```text
# Zed Extension Structure — Single Project (DEFAULT)
src/
├── lib.rs                  # ENHANCED: register providers into request execution; hold AzureTokenCache on extension state; expose auth seam
├── main.rs                 # Entry point shim (unchanged)
├── request_parser.rs       # ENHANCED: parse @cert/@cert-pass/@aws-sign-v4/@azure-ad directives + @auth digest into HttpRequest
├── executor.rs             # ENHANCED: invoke AuthProvider::prepare between resolution and dispatch; challenge-aware retry loop
├── response_formatter.rs   # ENHANCED: redacted auth events + new auth error rendering in panel output
├── error_handler.rs        # ENHANCED: new ExecutionError variants — UnsupportedDigestChallenge, DigestAuthFailed, ClientCertError, AwsCredentialError, TokenFetchError
├── config.rs               # (unchanged) — settings surface unchanged; directive args carry scheme config
├── http/
│   ├── client.rs           # ENHANCED: reserve TLS-attach seam on NativeHttpRequest (dormant until host TLS API)
│   ├── executor.rs         # ENHANCED: return response headers to caller for challenge detection; digest retry bridge
│   └── error.rs            # ENHANCED: classify mutual-TLS server-identity failures distinctly
├── panel/                  # (unchanged)
├── variables/              # (unchanged) — Feature 4 engine consumed, not modified
└── auth/                   # NEW: advanced authentication module
    ├── mod.rs              # Module declarations + AuthPreparation types
    ├── provider.rs         # AuthProvider trait + built-in Basic/Bearer adapter (wraps Feature 4 logic)
    ├── redactor.rs         # CredentialRedactor: single log-boundary filter (FR-012)
    ├── digest.rs           # DigestAuthProvider: challenge parse, MD5 response, cnonce, per-nonce nc, retry signal
    ├── client_cert.rs      # ClientCertAuthProvider: PKCS#12/PEM identity loading + validation (dormant attach)
    ├── aws_sigv4.rs        # AwsSigV4AuthProvider: canonical request, signing key, header decoration
    ├── aws_credentials.rs  # AwsCredentials resolution chain inline → env → ~/.aws/credentials (INI)
    ├── azure_ad.rs         # AzureAdAuthProvider: token fetch + per-session cache keyed (tenant, client_id)

tests/
├── mod.rs                  # Test module declarations (unchanged)
├── unit/
│   ├── mod.rs              # Declares new test modules
│   ├── auth_provider_test.rs        # NEW: trait contract, preparation, redaction boundary
│   ├── auth_digest_test.rs          # NEW: RFC 7616 vectors, cnonce/nc, unsupported challenge, stale nonce
│   ├── auth_client_cert_test.rs     # NEW: PKCS#12/PEM fixtures, passphrase errors, redaction
│   ├── auth_aws_sigv4_test.rs       # NEW: AWS SigV4 test vectors (s3/execute-api/dynamodb), payload hash
│   ├── auth_aws_credentials_test.rs # NEW: resolution order inline→env→file, profile, blocked error
│   ├── auth_azure_ad_test.rs        # NEW: mock token endpoint, cache hit/expiry/re-fetch, error paths
│   ├── request_parser_auth_test.rs  # NEW: @cert/@aws-sign-v4/@azure-ad/@auth digest parsing (via existing parser test module or this)
│   └── (existing test modules unchanged — must remain green)
├── integration/
│   └── (existing — unchanged)
└── contract/
    └── (existing — unchanged)

extension.toml                        # Extension manifest (unchanged)
Cargo.toml                            # Dependencies (+6 new WASH-safe crates)
```

**Structure Decision**: A new single `src/auth/` module hosts the four providers plus the `AuthProvider` seam and the `CredentialRedactor`, mirroring how Feature 003 grouped the engine under `src/http/` and Feature 4 grouped the engine under `src/variables/`. The existing Feature 4 `auth.rs` is *wrapped*, not rewritten: the base64 Basic/Bearer path becomes the trait's built-in behavior so its tests stay green. `request_parser.rs` owns the new `@`-directive parsing (it already owns `@auth`/`@name` line handling); `executor.rs` and `http/executor.rs` own the challenge-aware retry loop (status-less, keyed on `WWW-Authenticate`); `lib.rs` owns extension-stateful caches (Azure token). Each `auth/` file stays small and single-purpose for ≥90% per-module coverage.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Client-certificate **attach pending a host TLS API** (dormant engine seam) while still shipping parsing/loading/validation/redaction | `zed_extension_api` 0.1.0 `http-request` has no TLS/cert configuration surface (verified against every released `http-client.wit` up to 0.7.0); spec FR-005 mandates the identity be attachable, but the host cannot do it today | Dropping cert features entirely until a host API exists would ship none of the deterministic value (parse/load/validate/redact); spawning `openssl` violates Native Zed Integration. The seam activates without API changes to the rest of the design when the host gains TLS |
| Digest challenge detected via response-header presence instead of HTTP status | No release of the host API exposes `status_code` on `http-response`; a 401 is only observable through `WWW-Authenticate` | Trusting a tunneled/synthetic status would be off-contract with `http-client.wit` and fragile; header detection matches real server behavior |
| Read-only `std::fs` access to `~/.aws/credentials` | Worktree file reads are worktree-scoped; the AWS shared file lives outside any worktree at the user's home | `Worktree::read-text-file("~/.aws/credentials")` cannot reach it; delegating to the AWS CLI violates Native Zed Integration. The read is read-only and redacted; resolution order and profile selection are preserved |
