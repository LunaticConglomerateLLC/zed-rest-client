---

description: "Task list for Advanced Authentication (Digest, SSL Certs, AWS SigV4, Azure AD)"
---

# Tasks: Advanced Authentication (Digest, SSL Certs, AWS SigV4, Azure AD)

**Input**: Design documents from `/specs/005-advanced-authentication/`

**Prerequisites**: plan.md (required), spec.md (required for user stories), research.md, data-model.md, contracts/

**Tests**: Tests ARE included — the constitution enforces the TDD mandate (failing-first Red-Green) and the 90% coverage rule (SC-005), and the spec schedules them as T8. Every test task MUST be written and observed to fail BEFORE its implementation task, per the TDD mandate.

**Organization**: Tasks are grouped by user story to enable independent implementation and testing of each story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (e.g., US1, US2, US3)
- Include exact file paths in descriptions

## Path Conventions

- Single project (Zed extension): `src/`, `tests/` at repository root
- New auth module lives at `src/auth/`; tests at `tests/unit/auth_*_test.rs`
- Implementation branch: `005-advanced-authentication` (T1)

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Branch the repository, add the WASM-safe crypto/parse dependencies, and prove the toolchain builds for the extension target.

- [x] T001 Create branch `005-advanced-authentication` from the latest `main` (t1 in spec): `git checkout main && git pull origin main && git checkout -b 005-advanced-authentication` — verify clean origin; every later task commits to this branch
- [x] T002 Add six WASM-safe crates to `Cargo.toml`: `md-5 = "0.11"`, `sha2 = "0.11"`, `hmac = "0.13"`, `sha1 = "0.11"`, `pem = "4.0"`, `pkcs12 = "0.1"` (NOT the `0.2.0-pre` unstable) via `cargo add`
- [x] T003 Verify the extension target still builds with the new deps: `cargo build --target wasm32-wasip1` (must succeed; confirms WASM-safety of the six crates)

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core infrastructure that MUST be complete before ANY user story begins — the `AuthProvider` seam (FR-010 / T2), the new error variants, the `@`-directive parser extensions, the `CredentialRedactor` boundary (FR-012), and the executor wiring.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete.

- [x] T004 Add five `ExecutionError` variants to `src/error_handler.rs` with `Debug, Clone, PartialEq` derives and Display impls: `UnsupportedDigestChallenge(String)`, `DigestAuthFailed(String)`, `ClientCertError(String)`, `AwsCredentialError(String)`, `TokenFetchError(String)`; write failing-first tests in `tests/unit/error_handler_test.rs` asserting each Display message is friendly and never contains raw secrets
- [x] T005 Extract the `AuthProvider` trait + `AuthPreparation` enum (`Ready` / `ChallengeAwaited`) in `src/auth/provider.rs` (T2 refactor) — include a built-in Basic/Bearer adapter that WRAPS the existing `build_authorization_header`/`AuthDirective` logic in `src/variables/auth.rs` so the Feature 004 tests in `tests/unit/variables_auth_test.rs` stay green; write the failing-first contract test in `tests/unit/auth_provider_test.rs`
- [x] T006 [P] Implement `CredentialRedactor` in `src/auth/redactor.rs` — `redact_header`/`redact_text`/`is_sensitive_header` per `contracts/credential-redaction.md`; failing-first tests assert `Authorization`, `X-Amz-Security-Token`, passphrases, `client_secret`, and signatures render only as `"***"`
- [x] T007 [P] Extend `src/request_parser.rs` to parse `@auth digest`, `@cert <path>`, `@cert-pass <var>`, `@aws-sign-v4 <region> <service> [profile]`, `@azure-ad <tenant> <client_id> <client_secret> [scope]` into `HttpRequest` (bad arg counts / `@cert-pass` without `@cert` → `InvalidAuthDirective`); failing-first tests in `tests/unit/request_parser_auth_test.rs`
- [x] T008 Wire `AuthProvider::prepare` into `RequestExecution::execute` in `src/executor.rs` between variable resolution and `http::executor` dispatch — match on provider, pass requests through `CredentialRedactor` at the log boundary, and keep the Feature 004 unauth/basic/bearer behavior byte-identical (existing `tests/unit/executor_contract_test.rs` must stay green)
- [x] T009 [P] Reserve the dormant TLS attach seam on `NativeHttpRequest` in `src/http/client.rs` (documented `ClientIdentity` attach point) and add a distinct mutual-TLS server-identity branch to `classify` in `src/http/error.rs` so a server-identity TLS failure is not mislabeled `"TLS verification failed"`; failing-first tests in `src/http/error.rs` inline tests + `tests/unit/error_handler_test.rs`

**Checkpoint**: Foundation ready — the seam, errors, parser, redactor, and executor wiring exist; user story implementation can begin in parallel.

---

## Phase 3: User Story 1 - Digest Authentication (Priority: P1) 🎯 MVP

**Goal**: RFC 7616 Digest auth with `qop="auth"` + `algorithm="MD5"` — challenge interception via `WWW-Authenticate` (no host status code), computed `response`/`cnonce`/`nc`, one automatic retry, per-credentials `nc`.

**Independent Test**: Request against `httpbin.org/digest-auth/<user>/<pass>` completes in two round-trips (challenge + authenticated) asserting RFC-verifiable `response`, fresh `cnonce`, and monotonic `nc`; unsupported challenges block with `UnsupportedDigestChallenge` and never send a malformed header (SC-001, US1 AS1–4).

### Tests for User Story 1 (failing-first) ⚠️

- [x] T010 [P] [US1] Unit tests for RFC 7616 challenge parsing + response computation in `tests/unit/auth_digest_test.rs` — include the RFC 7616 known-answer vector (username `Mufasa`, realm `testrealm@host.com`, password `Circle Of Life`, GET `/dir/index.html`), asserting the exact printed `response` value
- [x] T011 [P] [US1] Unit tests for `cnonce`/`nc` behavior in `tests/unit/auth_digest_test.rs` — fresh `cnonce` per challenge, `nc` monotonic 00000001→00000002 across requests on the same nonce, reset on a new nonce, `stale=true` triggers one re-challenge, unsupported `algorithm`/`qop` → `UnsupportedDigestChallenge`

### Implementation for User Story 1

- [x] T012 [US1] Implement `DigestAuthProvider` with `DigestState` in `src/auth/digest.rs` (T3): parse challenge params (realm, nonce, opaque, qop, algorithm with quoted-value support), compute `MD5` response per RFC 7616 §3.4 via `md-5`, generate `cnonce`/track `nc`, safe default when `qop` omitted (depends on T004, T005)
- [x] T013 [US1] Implement the digest interception + retry loop in `src/executor.rs`/`src/http/executor.rs`: dispatch unauthenticated (`ChallengeAwaited`), detect `WWW-Authenticate: Digest` via response headers, compute + re-prepare + re-dispatch exactly once per challenge; still-401 or malformed challenge → `DigestAuthFailed` (depends on T012)
- [x] T014 [US1] Register `@auth digest` → `DigestAuthProvider` in `src/auth/provider.rs` and make `prepare` return `ChallengeAwaited` for digest while resolving username/password via the Feature 4 variables engine (FR-011) (depends on T007, T013)

**Checkpoint**: User Story 1 (Digest) is fully functional and testable independently — MVP delivery point.

---

## Phase 4: User Story 2 - SSL Client Certificates (Priority: P1)

**Goal**: Mutual-TLS identity support — `@cert`/`@cert-pass` directives, PKCS#12 (`.pfx`/`.p12`) and PEM (`.crt`+`.key`, combined) loading with passphrase via variables, fail-fast validation (FR-004/FR-005), with the TLS attach held at the dormant engine seam until a host TLS API exists (research #3).

**Independent Test**: Fixture-driven unit suite loads valid PKCS#12 and PEM identities and asserts clear `ClientCertError`s for missing/mismatched/malformed identities and wrong passphrases, with 0 raw passphrases in any error/log; a configured-but-invalid identity blocks before any request is dispatched (SC-002).

### Tests for User Story 2 (failing-first) ⚠️

- [x] T015 [P] [US2] Add certificate fixtures under `tests/fixtures/certs/`: a passphrase-protected `.pfx`/`.p12`, an unencrypted `.pfx`, a PEM `.crt`+`.key` pair, a combined `.pem`, a mismatched key/cert pair, and a bundle with no private key (generated with `openssl` during development only — fixture files are committed, generated keys are test-only material)
- [x] T016 [P] [US2] Unit tests for identity loading + all failure modes in `tests/unit/auth_client_cert_test.rs` per `contracts/client-certs.md`: missing file, malformed PKCS#12, wrong/missing passphrase, no private key, PEM key/cert mismatch — each asserted as `ClientCertError` and asserted to contain the path but NEVER the passphrase (SC-002 redaction)

### Implementation for User Story 2

- [x] T017 [US2] Implement `ClientCertAuthProvider` in `src/auth/client_cert.rs` (T4): `IdentitySource` (Pkcs12 / Pem / PemCombined), `load()` decoding via `pkcs12` crate (SafeBag + passphrase) and `pem` crate, unified `LoadedIdentity` { cert_chain, private_key }, fail-fast before any request (depends on T004, T015 static fixtures)
- [x] T018 [US2] Wire `@cert`/`@cert-pass` → `ClientCertAuthProvider` in `src/auth/provider.rs`, resolving the passphrase through the Feature 4 variables engine and routing it through `CredentialRedactor` (never hardcoded, FR-011) (depends on T007, T017)
- [x] T019 [US2] Integrate with the dormant attach seam from T009: `prepare` validates and holds the identity; add an executor-path test asserting an invalid identity provokes `ClientCertError` BEFORE dispatch (no handshake attempted, research #3 deviation honored) (depends on T009, T018)

**Checkpoint**: User Story 2 (Client certs) works independently; Stories 1 and 2 both fully functional.

---

## Phase 5: User Story 3 - AWS Signature v4 (Priority: P2)

**Goal**: SigV4 signing for `s3`, `execute-api`, `dynamodb` — canonical request, payload hash from actual body bytes, `Authorization`/`x-amz-date`/`x-amz-security-token` headers, with credential resolution inline → `AWS_*` env → `~/.aws/credentials` (FR-006/FR-007).

**Independent Test**: Unit suite asserts `Authorization` headers match AWS's documented canonical-request format against published test vectors for all three services; credential chain tests assert order and the blocked-execution error listing sources attempted when nothing resolves (SC-003, US3 AS1–4). No live AWS in CI.

### Tests for User Story 3 (failing-first) ⚠️

- [x] T020 [P] [US3] Unit tests for SigV4 canonical request + signing in `tests/unit/auth_aws_sigv4_test.rs` against the AWS SigV4 known-answer example (e.g. `GET /test.txt`), asserting `x-amz-date`, signed-headers list, and `Signature` hex byte-for-byte
- [x] T021 [P] [US3] Unit tests for `execute-api` and `dynamodb` canonical-request shapes + payload hash from real body bytes + `x-amz-security-token` presence in `tests/unit/auth_aws_sigv4_test.rs`
- [x] T022 [P] [US3] Unit tests for credential resolution order in `tests/unit/auth_aws_credentials_test.rs` (T6): inline → `AWS_*` process env → `~/.aws/credentials` (INI) honoring `AWS_PROFILE`/directive profile/`[default]`, malformed-file error, and blocked-execution `AwsCredentialError` listing sources attempted when none resolve (US3 AS4)

### Implementation for User Story 3

- [x] T023 [US3] Implement `AwsSigV4AuthProvider` + `AwsSigningContext` in `src/auth/aws_sigv4.rs` (T5): canonical request, string-to-sign with `chrono` `%Y%m%dT%H%M%SZ`, signing-key derivation, hex HMAC signature via `sha2`/`hmac`/`sha1` (service-name hash), header decoration (depends on T004, T020 vectors)
- [x] T024 [US3] Implement `AwsCredentials` resolution chain in `src/auth/aws_credentials.rs` (T6): inline → `std::env::var` for `AWS_ACCESS_KEY_ID`/`AWS_SECRET_ACCESS_KEY`/`AWS_SESSION_TOKEN`/`AWS_REGION` → `std::fs` INI parse of `~/.aws/credentials` (read-only, redacted) with profile selection; all sources attempted and listed on failure (depends on T022)
- [x] T025 [US3] Wire `@aws-sign-v4 <region> <service> [profile]` → `AwsSigV4AuthProvider` in `src/auth/provider.rs`; `prepare` signs headers (`Ready`); credentials may come from `{{aws_access_key_id}}`-style variables resolved first (FR-011) (depends on T007, T023, T024)

**Checkpoint**: User Story 3 (SigV4) works independently; Stories 1–3 functional.

---

## Phase 6: User Story 4 - Azure AD Client Credentials (Priority: P2)

**Goal**: OAuth 2.0 Client Credentials against `login.microsoftonline.com/{tenant}/oauth2/v2.0/token` with Bearer injection and a per-session in-memory token cache keyed by `(tenant, client_id)` (FR-008/FR-009).

**Independent Test**: Mock OAuth2 token endpoint drives the flow in tests — token fetched and injected as `Authorization: Bearer <token>`, second send within `expires_in` makes zero extra token round-trips, expiry triggers auto re-fetch, failures surface `TokenFetchError` with the `client_secret` never logged (SC-004, US4 AS1–4).

### Tests for User Story 4 (failing-first) ⚠️

- [x] T026 [P] [US4] Unit tests for token fetch + JSON parse + cache semantics in `tests/unit/auth_azure_ad_test.rs` against a local mock OAuth2 token endpoint (assert cache hit = no re-fetch, expiry = re-fetch, missing `expires_in` → conservative 300s default)
- [x] T027 [P] [US4] Unit tests for `TokenFetchError` paths in `tests/unit/auth_azure_ad_test.rs`: invalid client credentials, unknown tenant, network failure — each asserts the error message and logs contain NO `client_secret` value (via `CredentialRedactor`)

### Implementation for User Story 4

- [x] T028 [US4] Implement `AzureAdAuthProvider` + `AzureTokenCache` in `src/auth/azure_ad.rs` (T7): POST token request (grant_type=client_credentials, optional scope) via native `http_client::fetch`, `serde_json` parse of `access_token`/`expires_in`, cache keyed `(tenant, client_id)` with `expires_at` and 300s default (depends on T004, T026)
- [x] T029 [US4] Hold the `AzureTokenCache` on `ZedRestClientExtension` state in `src/lib.rs` (in-memory, extension session lifecycle per FR-009) and pass it into `AzureAdAuthProvider` (depends on T028)
- [x] T030 [US4] Wire `@azure-ad <tenant> <client_id> <client_secret> [scope]` → `AzureAdAuthProvider` in `src/auth/provider.rs`; `prepare` obtains-or-reuses the token and injects `Authorization: Bearer`, resolving credentials via variables and redacting the secret (depends on T007, T028, T029)

**Checkpoint**: User Story 4 (Azure AD) works independently; all four stories functional.

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Security hardening (redaction audit, T9), consolidated coverage, and living documentation (T10) covering all four schemes.

- [x] T031 [P] Full cross-scheme redaction integration tests in `tests/unit/auth_provider_test.rs` asserting SC-006: zero raw credentials across every success AND failure path of all four schemes (funnel emitted messages through `CredentialRedactor` and assert absence of raw values)
- [x] T032 [P] Security-hardening pass (T9): audit every log/error emission in `src/executor.rs`, `src/http/executor.rs`, and each provider in `src/auth/` routes through `CredentialRedactor`; confirm `src/auth/redactor.rs` `is_sensitive_header` covers `Authorization`, `Proxy-Authorization`, `X-Amz-Security-Token`, `X-Amz-Credential`, `X-Amz-Signature`, and `*password|secret|token*` header names
- [x] T033 [P] Coverage gate (T8): run `cargo llvm-cov --all-targets --fail-under-lines 90` and close gaps until the project AND each `src/auth/` module are ≥90% (SC-005), without regressing existing modules
- [x] T034 [P] Living documentation (T10): update `USAGE.md` (working `.http` example per scheme: `@auth digest`, `@cert`/`@cert-pass`, `@aws-sign-v4`, `@azure-ad` + redaction note), `README.md`, `ARCHITECTURE.md` (new `src/auth/` module + dormant TLS seam), and `CHANGELOG.md`
- [x] T035 Run `quickstart.md` validation end-to-end: `cargo fmt -- --check`, `cargo clippy -- -D warnings`, `cargo audit`, full test suite, coverage ≥90%; commit incrementally with Conventional Commits (`refactor(auth):` for T005/T008/T009, `feat(auth):` per scheme, `test(auth):` for test tasks, `docs(auth):` for T034); PREPARE the single `005-advanced-authentication`→`main` Pull Request whose description summarizes the four auth methods per Merge & Delivery Discipline

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: No dependencies — can start immediately
- **Foundational (Phase 2)**: Depends on Setup completion — BLOCKS all user stories
- **User Stories (Phase 3+)**: All depend on Foundational phase (seam + errors + parser + redactor)
  - US1 (Phase 3) and US2 (Phase 4): independent of each other after Phase 2 → parallelizable
  - US3 (Phase 5) and US4 (Phase 6): independent of each other and of US1/US2 after Phase 2 → parallelizable
- **Polish (Phase 7)**: Depends on all four user stories; T031/T032/T033/T034 marked [P] can run in parallel

### User Story Dependencies

- **User Story 1 - Digest (P1)**: after Phase 2; no other-story deps (data flow: executor + http executor touch only digest paths)
- **User Story 2 - Client Certs (P1)**: after Phase 2 + T009 (dormant seam); no other-story deps
- **User Story 3 - SigV4 (P2)**: after Phase 2; no other-story deps
- **User Story 4 - Azure (P2)**: after Phase 2; no other-story deps (cache held on `ZedRestClientExtension` in `src/lib.rs`, which the other stories do not modify)

### Within Each User Story

- Tests MUST be written and observed to FAIL before implementation (TDD mandate)
- Provider implementation (T012/T017/T023/T028) before executor/provider wiring (T013/T018/T025/T030)
- Story complete before moving to the next priority

### Parallel Opportunities

- Setup: T002 and T003 are sequential (T003 depends on T002); T001 first
- Foundational: T006, T007, T009 are [P] — different files, no deps; T005 before T008 (wiring); T004 before all providers
- User stories: after Phase 2, all four stories can proceed in parallel (different files: `src/auth/digest.rs`, `client_cert.rs`, `aws_sigv4.rs`+`aws_credentials.rs`, `azure_ad.rs`)
- Tests within a story are [P] (may reference the same new test file, so split distinct test functions and merge)

---

## Parallel Example: User Story 1 + User Story 3 (after Foundational)

```bash
# Launch US1 tests together (failing-first) then implementation:
Task: "Unit tests for RFC 7616 vectors in tests/unit/auth_digest_test.rs"
Task: "Unit tests for cnonce/nc in tests/unit/auth_digest_test.rs"

# Simultaneously, US3 tests then implementation (different files):
Task: "Unit tests for SigV4 vectors in tests/unit/auth_aws_sigv4_test.rs"
Task: "Unit tests for credential resolution in tests/unit/auth_aws_credentials_test.rs"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Complete Phase 1: Setup (branch + deps + target build)
2. Complete Phase 2: Foundational (CRITICAL — blocks all stories)
3. Complete Phase 3: User Story 1 (Digest)
4. **STOP and VALIDATE**: Test Digest independently — `cargo test auth_digest` + manual httpbin scenario (quickstart.md #1) + coverage ≥90%
5. This is the first shippable increment (Digest is the dependency-free P1 story)

### Incremental Delivery

1. Setup + Foundational → foundation ready
2. Add User Story 1 (Digest) → test independently → MVP
3. Add User Story 2 (Client certs) → test independently
4. Add User Story 3 (SigV4) → test independently
5. Add User Story 4 (Azure) → test independently
6. Polish phase (redaction audit, coverage, docs) → single PR per Merge & Delivery Discipline

### Parallel Team Strategy

With multiple developers:

1. Team completes Setup + Foundational together
2. Once Foundational is done:
   - Developer A: User Story 1 (Digest)
   - Developer B: User Story 2 (Client certs)
   - Developer C: User Story 3 (SigV4)
   - Developer D: User Story 4 (Azure)
3. Stories complete and integrate independently; Polish phase converges on the single PR

---

## Notes

- [P] tasks = different files, no dependencies
- [Story] label maps task to specific user story for traceability
- Each user story is independently completable and testable
- Verify tests FAIL before implementing (TDD mandate)
- Commit after each task or logical group using Conventional Commits (all on `005-advanced-authentication`)
- Stop at any checkpoint to validate the story independently
- Avoid: vague tasks, same-file conflicts, cross-story dependencies that break independence (the only shared files across stories are the Phase 2 foundational files and `src/auth/provider.rs` wiring tasks, which are sequenced per story)

---

## Phase 8: Convergence

**Purpose**: Close the convergence findings (F1–F2) surfaced by `/speckit.converge` after the Phase 1–7 implement pass.

- [x] T036 Handle `stale=true` Digest re-challenge in `src/executor.rs` `digest_handshake` per `contracts/digest.md` stale rule + `data-model.md` "Digest nc lifecycle": after the first authenticated re-dispatch, if a residual `WWW-Authenticate: Digest` challenge with the SAME `nonce` and `stale=true` is present, call `provider.handle_challenge` once more (fresh `cnonce`, `nc=00000002`) and re-dispatch (≤1 retry); only if it still challenges/malformed return `DigestAuthFailed`. Use `DigestAuthProvider::current_nonce()`/state so a genuinely new nonce is a fresh `nc=00000001` (partial)
- [x] T037 Route response-header rendering through `CredentialRedactor` on the panel output path per `plan.md` `src/response_formatter.rs` ENHANCED "redacted auth events" + `SC-006`: apply `CredentialRedactor::redact_header` in `src/panel/renderer.rs` `render_headers` (and the public `format_header_row`/`render` paths) so a server that echoes `Authorization`/`X-Amz-Security-Token`/etc. never prints raw credentials in the response panel; add a regression test asserting an echoed sensitive header renders "***" (partial)
