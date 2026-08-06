# Feature Specification: Advanced Authentication (Digest, SSL Certs, AWS SigV4, Azure AD)

**Feature Branch**: `005-advanced-authentication`

**Created**: 2026-08-03

**Status**: Draft

**Input**: User description: "Advanced Authentication — Digest Auth (RFC 7616), SSL Client Certificates (mutual TLS), AWS Signature v4 signing, and Azure AD / Microsoft Identity Platform (OAuth 2.0 Client Credentials) for the Zed REST Client, building on the native reqwest engine and the existing variables & Basic/Bearer auth from Feature 4."

## Clarifications

### Session 2026-08-03

- Q1: What is the name of the implementation branch created from `main`? → A1: `005-advanced-authentication` — the current feature name per the repo `NNN-slug` convention, not the literal `feature/5-advanced-auth` from the prompt. Recorded in Feature Branch, T1, and Merge & Delivery Discipline.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Authenticate with Digest Auth (Priority: P1)

As a developer, I want to authenticate requests against APIs that require **HTTP Digest Authentication** (RFC 7616) so that the client automatically performs the challenge-response flow — parsing the `WWW-Authenticate` challenge, computing the `response` hash, generating a `cnonce`, and incrementing the nonce counter (`nc`) across requests.

**Why this priority**: Digest auth is a top-requested native capability and the most self-contained of the four stories; it is the only one that requires no external account, key, or certificate setup, so it delivers value with the lowest adoption friction.

**Independent Test**: Can be fully tested by executing a request against a Digest-protected public endpoint (e.g., `httpbin.org/digest-auth/<user>/<pass>`), asserting the first attempt is intercepted on the 401 challenge and the re-sent request returns 200 with the authenticated user echoed in the response body.

**Acceptance Scenarios**:

1. **Given** the user configures Digest auth on a request with username and password, **When** the request is executed against a server that issues a `401 Unauthorized` with a `WWW-Authenticate: Digest` challenge, **Then** the client retries automatically with a computed `Authorization: Digest` header and the final response status is 200.
2. **Given** the server challenge includes `realm`, `nonce`, `qop="auth"`, and `algorithm="MD5"`, **When** the client computes the digest, **Then** the resulting `response` value matches RFC 7616 when verified against the known credentials, and a fresh random `cnonce` plus `nc=00000001` are included.
3. **Given** a sequence of requests to a Digest-protected endpoint, **When** each request is sent, **Then** the nonce counter `nc` increments monotonically (00000001, 00000002, …) and the `response` is recomputed per request.
4. **Given** a server issues a challenge with an algorithm or quality-of-protection value outside the supported set, **When** the client receives the 401, **Then** a clear user-facing error explains the unsupported challenge rather than sending a malformed header.

---

### User Story 2 - Authenticate with SSL Client Certificates (Priority: P1)

As a developer, I want to authenticate using **SSL client certificates** for mutual TLS so that I can connect to servers that require a client certificate (`PKCS#12` `.pfx`/`.p12` or PEM `.pem`/`.crt` + `.key`), specifying the certificate path and an optional passphrase via variables, never hardcoded.

**Why this priority**: Client-certificate auth is a hard requirement for many enterprise and internal APIs and is fully independent of the other three stories. The passphrase-via-variables rule ties it directly to the Feature 4 variables engine.

**Independent Test**: Can be fully tested by configuring a request with a test PKCS#12 certificate and connecting to a local TLS test server that asserts the client certificate; a valid certificate yields a 200 with mutual-TLS success, and a missing/incorrect certificate yields the expected handshake failure.

**Acceptance Scenarios**:

1. **Given** a request sets `@cert /path/to/cert.pfx` and `@cert-pass {{cert_pass}}`, **When** the request runs against a server requiring client certs, **Then** the mutual TLS handshake succeeds and the response status is 200.
2. **Given** the certificate is provided in PEM form with a separate key file (`.crt`/`.pem` + `.key`), **When** the request runs, **Then** the certificate and key are combined and presented during the TLS handshake successfully.
3. **Given** a passphrase-protected certificate whose passphrase resolves from a variable with a wrong value, **When** the request runs, **Then** a clear error explains the passphrase/identity loading failure, and the raw passphrase never appears in logs.
4. **Given** no client certificate is configured but the server requires one, **When** the handshake fails, **Then** the user sees the TLS failure clearly attributed to a missing client certificate.

---

### User Story 3 - Sign Requests with AWS Signature v4 (Priority: P2)

As a developer, I want to send signed requests to **AWS services** using **AWS Signature v4** (SigV4) so that the client constructs the canonical request, signs it with AWS access/secret keys (and optional session token), and adds the `X-Amz-Date`, `Authorization`, and `X-Amz-Security-Token` headers automatically for the specified region and service (e.g., `us-east-1` / `s3`).

**Why this priority**: SigV4 is essential for developers testing against AWS services, but it requires credential configuration and is more complex to validate than Stories 1–2, so it sits at P2.

**Independent Test**: Can be fully tested by signing a request for the `s3`, `execute-api`, and `dynamodb` services and validating the constructed `Authorization` header against AWS's documented canonical-request algorithm (or a mock validator); with credentials supplied inline, the signed request is accepted by AWS where a real endpoint is reachable.

**Acceptance Scenarios**:

1. **Given** a request configured with `@aws-sign-v4` with region and service, plus access key, secret key, and optional session token, **When** the request executes, **Then** the `Authorization` header conforms to AWS's SigV4 canonical format (`AWS4-HMAC-SHA256 Credential=…/SignedHeaders=…/Signature=…`), `X-Amz-Date` is present, and `X-Amz-Security-Token` is added when a session token exists.
2. **Given** credentials are not inline, **When** the request executes, **Then** the standard AWS process environment variables (`AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_SESSION_TOKEN`, `AWS_REGION`) are used.
3. **Given** no inline or process-environment credentials are available, **When** the request executes, **Then** the shared AWS credentials file (`~/.aws/credentials`) is read as a fallback, honoring any active AWS profile selection.
4. **Given** no credentials can be resolved from any source, **When** the request executes, **Then** execution is blocked with a clear error listing the sources attempted, and no key material is ever logged.

---

### User Story 4 - Authenticate with Azure AD / Microsoft Identity Platform (Priority: P2)

As a developer, I want to authenticate with **Azure AD / Microsoft Identity Platform** using the OAuth 2.0 **Client Credentials** flow so that the client silently obtains an access token from `login.microsoftonline.com` and attaches it as an `Authorization: Bearer <token>` header, caching the token for its lifetime to avoid unnecessary round-trips.

**Why this priority**: Azure AD authentication unlocks testing of Microsoft 365 / Azure APIs and is the largest addressable external ecosystem, but it requires an Azure tenant/client registration to exercise, so it ships after the dependency-free stories.

**Independent Test**: Can be tested against a valid tenant/client ID/secret (or a local mock OAuth2 token endpoint) by asserting the client obtains a JWT from the token endpoint and injects it as `Authorization: Bearer <token>`; a second request within the token's validity period reuses the cached token with no additional token-endpoint call.

**Acceptance Scenarios**:

1. **Given** a request configured with `@azure-ad` providing tenant, client ID, and client secret, **When** the request executes, **Then** a token is obtained from the tenant's token endpoint (`/oauth2/v2.0/token`, `grant_type=client_credentials`) and the request carries `Authorization: Bearer <token>`.
2. **Given** the token has been obtained and is still valid, **When** a subsequent request executes, **Then** the cached token is reused and no new token-endpoint round-trip occurs.
3. **Given** the cached token has expired, **When** a subsequent request executes, **Then** a fresh token is fetched automatically and used.
4. **Given** the token request fails (invalid credentials, wrong tenant, network error), **When** the request executes, **Then** a clear error is shown and the raw secret is never logged.

---

### Edge Cases

- What happens when a Digest challenge omits `qop` or uses `algorithm="SHA-256"`? SHA-256 and `qop=auth-int` are out of scope initially (explicit user error, or handled per scope note); MD5 / `qop=auth` is the required baseline.
- How does the client behave when two requests share one credentials context for Digest? The `nc` counter increments across requests sharing the same challenge nonce; a stale nonce triggers a new 401 and re-challenge.
- What happens when a certificate file is missing, malformed, or encrypted with an unknown cipher? A clear file-loading error is surfaced and execution is blocked; the path and errors are logged but never the passphrase.
- What happens when a PKCS#12 bundle contains no private key or the PEM key/cert pair is mismatched? The identity-loading step fails with a clear error before any request is sent.
- What happens when the SigV4 canonical request includes a payload body or specific headers? Body hash (`x-amz-content-sha256`) and all signed headers are included per AWS's canonical-request algorithm so signed requests are accepted.
- What happens when a request body is non-empty and unsigned services reject the `UNAUTHORIZED` payload? The payload hash is always computed from the actual body bytes.
- What happens when an Azure token response lacks `expires_in`? A conservative default expiry is used and the token is fetched again on the next request rather than risking reuse of an expired token.
- What happens if the user supplies an inline value and the same variable exists in the environment? Inline/request configuration takes precedence, then process environment, then credential file — mirroring the Feature 4 precedence philosophy, and all credential resolution is redacted in logs.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: System MUST support HTTP Digest Authentication (RFC 7616) that intercepts the `401 Unauthorized` / `WWW-Authenticate: Digest` challenge and re-sends the request with a computed `Authorization: Digest` header.
- **FR-002**: System MUST parse challenge parameters `realm`, `nonce`, `opaque`, `qop`, and `algorithm` — computing `response` from username, password, realm, nonce, method, URI, and (when `qop` is present) `cnonce` and `nc`; MUST support `qop="auth"` with `algorithm="MD5"` as the initial baseline.
- **FR-003**: System MUST generate a fresh random `cnonce` per challenge and maintain a per-credentials nonce counter (`nc`) that increments across requests against the same nonce.
- **FR-004**: System MUST load SSL client identities from PKCS#12 (`.pfx`/`.p12`) and PEM (`.crt`/`.pem` + `.key`, or combined PEM) files, with an optional passphrase resolved from variables / environment — never hardcoded and never logged.
- **FR-005**: System MUST attach the loaded identity to the native HTTP engine's TLS configuration for mutual TLS; missing or mismatched certificates MUST block execution with a clear error.
- **FR-006**: System MUST sign requests with AWS Signature v4, producing AWS-canonical `Authorization` headers plus `X-Amz-Date` and, when present, `X-Amz-Security-Token`; MUST support at minimum the `s3`, `execute-api`, and `dynamodb` services, with user-configured region and service.
- **FR-007**: System MUST resolve AWS credentials from, in order: (1) inline request configuration, (2) standard AWS process environment variables, (3) the shared AWS credentials file (`~/.aws/credentials`) as a fallback; failure to resolve MUST block execution with a clear listing of sources attempted.
- **FR-008**: System MUST perform the Azure AD / Microsoft Identity Platform OAuth 2.0 Client Credentials flow against `https://login.microsoftonline.com/{tenant}/oauth2/v2.0/token`, and inject the returned access token as `Authorization: Bearer <token>`.
- **FR-009**: System MUST cache the Azure access token in memory for the duration of its `expires_in`, reusing it across requests and re-fetching automatically on expiry; the cache MUST live for the extension's session lifecycle.
- **FR-010**: System MUST expose a unified, extensible authentication abstraction so that additional schemes (OAuth2 PKCE, Cognito, GCP) can be added without changing request-execution flow.
- **FR-011**: System MUST integrate all four methods with the native HTTP engine and the existing variables system, so credentials can be supplied via `{{variable}}` placeholders (e.g., `{{aws_access_key_id}}`).
- **FR-012**: System MUST never log raw secrets — credentials, passphrases, tokens, signatures — in any log output; logs MUST use redacted placeholders.

### Key Entities

- **AuthScheme / AuthProvider**: The extensible authentication abstraction representing one of Digest, ClientCert, AwsSigV4, or AzureAd, applied to a request; future schemes plug into the same seam.
- **DigestChallenge**: The parsed `WWW-Authenticate` parameters (`realm`, `nonce`, `qop`, `algorithm`, `opaque`) along with the per-challenge `cnonce` and per-credentials nonce counter `nc`.
- **ClientIdentity**: A loaded TLS identity (certificate + private key) with optional passphrase; format-agnostic after loading (PKCS#12 or PEM).
- **AwsCredentials**: The access key ID, secret access key, optional session token, region, and service used for signing; resolvable from inline, process environment, or credential file.
- **AwsSigningContext**: The canonical-request inputs (method, URI, headers, payload hash, timestamps) that yield the SigV4 `Authorization` header.
- **AzureToken**: The cached OAuth 2.0 access token with its expiration; an in-memory store tied to the extension lifecycle, keyed by tenant + client ID.
- **CredentialRedactor**: The logging boundary that ensures raw key material never reaches logs.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% of Digest-authenticated requests against a Digest-protected server (or local validator) complete automatically with a 200 response in two round-trips (challenge + authenticated request), with RFC-verifiable `response`, `cnonce`, and monotonically increasing `nc`.
- **SC-002**: 100% of requests configured with a valid client certificate complete a successful mutual TLS handshake and return 200; 100% of invalid/missing certificate cases fail fast with a clear error and 0 raw passphrases in logs.
- **SC-003**: SigV4-signed requests for `s3`, `execute-api`, and `dynamodb` produce `Authorization` headers that match AWS's canonical-request format in 100% of test cases, verified against AWS test vectors or a mock validator.
- **SC-004**: 100% of Azure AD requests obtain an access token within 2 seconds from a reachable token endpoint and inject it as a Bearer header; repeated requests within the token lifetime trigger no additional token round-trips; expired-token cases recover automatically.
- **SC-005**: Each of the four authentication modules achieves ≥90% test coverage per the constitution's 90% Rule, including unit and integration tests.
- **SC-006**: 100% of requests combining any auth method with environment-variable credentials resolve correctly; 0 raw credential values appear in any log output across the full test suite.

## Assumptions

- This feature builds on the native HTTP engine (Feature 3) and the variables (env, `.env`, dynamic, response) plus Basic/Bearer auth from Feature 4; no changes to those subsystems are required beyond consumption and reuse of the `AuthProvider` seam.
- Digest baseline support is `qop="auth"` with `algorithm="MD5"` per the RFC 7616 scope note; SHA-256 (`algorithm=SHA-256`) and `qop="auth-int"` are follow-ups and MUST produce a clear unsupported-challenge error if encountered.
- Certificate passphrases and all credentials are provided via variables and/or environment variables; secrets are entered and stored per existing project security guidance (never in plaintext committed code, never logged).
- AWS credentials follow the established resolution order: inline → `AWS_*` process environment variables → `~/.aws/credentials` shared file (honoring a selected profile). IAM roles / instance metadata resolution is out of scope for this feature.
- Azure AD MVP is the Client Credentials flow only; authorization code, PKCE, refresh-token rotation, and interactive MFA are explicitly out of scope. A local mock OAuth2 token endpoint may be used for CI tests where live tenant credentials are unavailable.
- Public test endpoints (`httpbin.org/digest-auth`, `httpbin.org/bearer`) may be used for acceptance testing; CI must not be flaky-dependent, so tests run against the live endpoints only when reachable and otherwise against local mocks.
- The name used for the unified auth abstraction and its integration points follows the existing Feature 4 conventions; the exact method names are implementation details deferred to the planning phase.
- Signature and token computation follow their published standards (RFC 7616, AWS SigV4 spec, OAuth 2.0 Client Credentials), so the spec team should not need to re-derive them.

## Technical Constraints & Data Structures

The following constraints and ordering are mandated for the implementation planning phase; they are recorded here as signed decisions from the feature author.

**Execution order for authenticated requests**:

1. Parse auth directives from `.http` blocks (`@auth digest`, `@cert`, `@aws-sign-v4`, `@azure-ad`).
2. Resolve all credential values through the Feature 4 variable system *before* constructing the request.
3. Construct the request and dispatch through the native HTTP engine with the applicable auth provider:
   - Digest: send unauthenticated, on 401 parse the challenge, compute `response`/`cnonce`/`nc`, re-send (max one automatic retry per challenge).
   - Client cert: load the identity into the TLS configuration before the handshake.
   - SigV4: sign headers per the canonical-request algorithm before dispatch.
   - Azure AD: obtain-or-reuse cached token, then attach as `Authorization: Bearer`.
4. Apply the credential-redaction boundary so no raw secrets reach logs.

**Core data structures (planned contracts for planning phase)**:

- **`AuthProvider` trait**: unified seam; each scheme (Digest, ClientCert, AwsSigV4, AzureAd) implements it; extensible for future schemes.
- **`DigestAuthProvider`**: holds username/password, generates `cnonce`, owns per-challenge `nc`, parses challenges, computes hashes.
- **`ClientCertAuthProvider`**: loads and holds a `Identity` (PKCS#12 or PEM), applies passphrase via variable resolution.
- **`AwsSigV4AuthProvider`**: resolves `AwsCredentials` (inline → env → file), produces canonical request + `Authorization` header.
- **`AzureAdAuthProvider`**: performs client-credentials token fetch, holds the in-memory token cache keyed by tenant+client, handles expiry.
- **`CredentialRedactor`**: central logging filter that redacts secrets in all logs.

## Prioritized Implementation Tasks (10 tasks)

1. **T1 — Create branch `005-advanced-authentication` from `main`**: Branch the repository at the latest `main` before any implementation begins; every subsequent task is committed on this branch.
2. **T2 — Extract a common `AuthProvider` trait and wire the seam into request execution** (`refactor(auth)`): introduce the unified abstraction and integrate it with the native engine request path taken from Feature 4's auth, such that each new method slots in cleanly.
3. **T3 — Digest Authentication** (`feat(auth)`): challenge parsing, `response`/`cnonce`/`nc` computation with `qop="auth"` and `algorithm="MD5"`, 401 interception and re-send, per-credentials `nc` bookkeeping.
4. **T4 — SSL Client Certificates (mutual TLS)** (`feat(auth)`): identity loading from `.pfx`/`.p12` (PKCS#12) and PEM (`crt/key`) with passphrase from variables, attaching the identity to the engine's TLS configuration.
5. **T5 — AWS Signature v4 signing** (`feat(auth)`): canonical request construction, payload hashing, `Authorization` + `X-Amz-Date` + `X-Amz-Security-Token` headers, region/service configuration, support for `s3`, `execute-api`, `dynamodb`.
6. **T6 — AWS credential resolution: inline → environment → credential file** (`feat(auth)`): ordered credential lookup producing a clear blocked-execution error when unresolvable, honoring profile selection from `~/.aws/credentials`.
7. **T7 — Azure AD / Microsoft Identity Platform Client Credentials** (`feat(auth)`): token endpoint call, Bearer injection, in-memory token cache keyed by tenant+client with expiry-based re-fetch.
8. **T8 — Unit & integration tests for each auth method** (`test(auth)`): dedicated test suites per module (challenge vectors, cnonce/nc, cert handshake against a local TLS server, SigV4 AWS test vectors, mock OAuth2 token flow) meeting the ≥90% coverage rule.
9. **T9 — Security hardening: credential redaction & error paths** (`refactor(auth)` or `fix(auth)`): assert 0 raw secrets in logs across all methods via the redaction boundary and encrypted/redacted error messages.
10. **T10 — Documentation: USAGE.md / README / ARCHITECTURE / CHANGELOG** (`docs(auth)`): working `.http` examples for each of the 4 methods per the Living Documentation policy.

## Constitution Alignment

| Principle | How This Feature Aligns |
|:---|:---|
| **Native Zed Integration** | All four methods are implemented in Rust inside the extension against the native HTTP engine — no CLI delegation. |
| **Zero-Compromise Quality** | Robust error handling for every failure path (stale nonce, bad cert, unresolvable keys, expired tokens) with comprehensive tests. |
| **Test-Driven Development Mandate** | Each task ships with a failing-first test (Red-Green-Refactor); challenge vectors, SigV4 AWS vectors, cert handshakes, and cached-token flows are all covered by dedicated suites. |
| **Security** | No raw secrets ever logged; passphrases and credentials come from variables/env per the constitution's security rule; credential-redaction is audited by tests. |
| **Living Documentation** | USAGE.md, README.md, ARCHITECTURE.md, and CHANGELOG.md updated as part of this feature (T10). |
| **Spec-First Execution** | Digest/SigV4 behavior stays consistent with the existing OpenAPI-driven request validation flow. |

## Merge & Delivery Discipline

- **Branch**: All work MUST be performed on the dedicated branch `005-advanced-authentication` (the current feature name, matching the repo `NNN-slug` convention and the feature directory), created from the latest `main` **before** any implementation starts (T1).
- **Incremental commits**: The feature MUST NOT be delivered as a single monolithic commit. Each task MUST be committed independently using **Conventional Commits**, at minimum: `feat(auth):` for Digest, SSL certs, SigV4, and Azure AD support; `test(auth):` for the unit tests; `docs(auth):` for documentation; `refactor(auth):` for the extraction of the common auth trait and security hardening.
- **Single Pull Request**: Merge to `main` is ONLY permitted via a single Pull Request from `005-advanced-authentication` to `main` that contains ALL incremental commits. The PR description MUST summarize the four new authentication methods and reference this specification.
- **CI gates**: The PR MUST pass all CI checks before merging — full test suite, ≥90% coverage gate, TDD compliance check, `cargo clippy -- -D warnings`, `cargo fmt --check`, and `cargo audit`.
- **Release note**: The PR merges by squash into `main` with a Conventional Commit message; release-please automation generates the corresponding changelog entries and bump.

## Data Structures — Behavior Contracts

- **`AuthProvider`** (trait common to all methods):
  - **Inputs**: fully variable-resolved request (method, URL, headers, body) plus scheme-specific configuration.
  - **Output**: a request-ready form of the request (mutated headers / TLS config / retry behavior) with no raw secrets exposed to the executor.

- **`DigestAuthProvider`**:
  - **Inputs**: `WWW-Authenticate: Digest` challenge string; credentials; current nonce counter.
  - **Outputs**: the `Authorization: Digest` header value, an incremented `nc`, and a fresh `cnonce`; signals "unsupported challenge" errors for out-of-scope algorithms/qop.

- **`ClientCertAuthProvider`**:
  - **Inputs**: certificate path(s) and optional passphrase (variable-resolved).
  - **Outputs**: an engine-attachable TLS identity, applied before the handshake; clear load failures for missing/mismatched files.

- **`AwsSigV4AuthProvider`**:
  - **Inputs**: region, service, credentials (inline → env → credential file).
  - **Outputs**: canonical `Authorization` header plus `X-Amz-Date` / `X-Amz-Security-Token`; explicit blocked-execution error when no credentials resolve.

- **`AzureAdAuthProvider`**:
  - **Inputs**: tenant, client ID, client secret (variable-resolved).
  - **Outputs**: `Authorization: Bearer <token>` header; cached token reused within `expires_in`; automatic re-fetch on expiry or failure.
