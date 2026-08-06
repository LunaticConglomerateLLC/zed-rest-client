# Research: Advanced Authentication (Digest, SSL Certs, AWS SigV4, Azure AD)

**Feature**: `005-advanced-authentication`
**Phase**: 0 (research consolidation)
**Date**: 2026-08-03

## Unknowns Resolved

### 1. How does the extension detect a Digest challenge when the host API exposes no HTTP status code?

**Decision**: Digest interception is triggered by the presence of a `WWW-Authenticate` response header containing a `Digest` scheme — never by inspecting a status code. The native engine's `EngineResponse` returns `(headers, body)` and only synthesizes a nominal `status_code: 200`. The response headers are the only reliable signal. Flow: dispatch unauthenticated → if `WWW-Authenticate` includes a `Digest` challenge, parse it, compute the `Authorization: Digest` header, and re-dispatch exactly once (one automatic retry per challenge, per spec execution-order rule 3).

**Rationale**: Verified against the pinned `zed_extension_api` 0.1.0 `http-client.wit` (and byte-identical in every released version up to 0.7.0): record `http-response { headers, body }` has no status field, and `fetch` returns `result<http-response, string>`. A `401` from a Digest server must instruct the client via `WWW-Authenticate`, so header-presence detection matches how servers actually behave.

**Alternatives considered**:
- Depending on httpbin's body echo (`"authenticated": true`) as the success check: rejected as the primary signal — it is endpoint specific; used only to assert success in acceptance tests.
- Tunneling the status via a synthesized header: rejected — out of contract with `http-client.wit` shapes, and no host status exists to tunnel.

### 2. Should the DLL/extension add crypto crates to compute MD5, SHA-256, and HMAC-SHA256?

**Decision**: Yes. Add pure-Rust `md-5` (Digest `response`), `sha2` (SigV4 payload/derived-key hashing), `hmac` (SigV4 HMAC-SHA256), and `sha1` (SigV4 service-name hashing) plus the certificate-parsing crates `pem` and `pkcs12` (see #4). All were verified addable with dry-run `cargo add` and are `no_std`-clean, WASM-safe pure-Rust crates that compile for `wasm32-wasip1` as a `cdylib`. The extension's only crypto need in 004 was `base64` — a 30-line clean-room encoder — but that approach does not scale to digest/SigV4; reimplementing MD5/SHA/HMAC clean-room would be unmaintainable and error-prone for standards-verified output.

**Rationale**: Digests and signatures MUST match published standards byte-for-byte; RustCrypto's `md-5`, `sha1`, `sha2`, `hmac` are the authoritative, audited implementations. Pin `pkcs12 = "0.1"` (RustCrypto formats, stable; 0.2.0 is `-pre` unstable).

**Alternatives considered**:
- Clean-room implementations: rejected — cryptographic correctness risk with zero benefit; tests must verify against RFC/AWS vectors.
- Feature-gated heavy HTTP stack (`reqwest` + `tokio` + `native-tls`): rejected — reintroduces the WASM compile constraints already documented in Feature 003 (threads, sockets, system TLS).

### 3. Can the extension attach a client certificate to the TLS handshake via the host HTTP engine?

**Decision**: **No — for the pinned host API.** `http-request` in `zed_extension_api` 0.1.0 `http-client.wit` carries only `{ method, url, headers, body, redirect-policy }`; there is no TLS/certificate configuration surface, and `fetch()` cannot attach a client identity. SSL-client-cert support therefore ships in two layers:
1. **Delivered now**: directive parsing (`@cert`/`@cert-pass`), identity loading from PKCS#12 (`.pfx`/`.p12`) and PEM (`.crt`/`.pem` + `.key` or combined), passphrase resolution through the variables engine, strong validation with clear blocked-execution errors, and full credential redaction.
2. **Documented pending capability**: the faithful TLS attach point inside the native engine (`src/http/client.rs` / the engine seam) is a reserved `AuthProvider` boundary that becomes active the moment a host TLS API exists.

**Rationale**: Mutual TLS cannot be faked; the feature must still deliver all parse/load/validate functionality so that certificate-based flows are configured, validated, and fail-fast-correct today, and attach as a host capability later. This is the spec's own execution-order rule 3 ("load the identity into the TLS configuration before the handshake") honoured as far as the host allows.

**Alternatives considered**:
- Dropping cert support entirely pending a host API: rejected — the spec mandatorily ships client-cert parsing and identity loading (FR-004/FR-005), and most of the value is deterministic and host-independent.
- Spawning `openssl s_client`: rejected — violates Native Zed Integration (no CLI delegation).

### 4. How are PKCS#12 and PEM identities actually parsed?

**Decision**: 
- **PKCS#12** (`.pfx`/`.p12`): `pkcs12` crate (RustCrypto, v0.1) — decrypt the `SafeBag` with the variable-resolved passphrase, extract certificate + private key. Features `kdf` uses `digest`.
- **PEM** (`.crt`/`.pem` + `.key` / combined): `pem` crate (jcreekmore/pem-rs, v4) — parse `BEGIN ... END` blocks; match a key/cert pair (optionally combined in one file).
- Formats are unified behind a single loaded `ClientIdentity` (chain + private key) so the engine seam is format-agnostic per the spec's Key Entity.

**Rationale**: Both crates are pure-Rust, `no_std`-friendly, WASM-safe. Verified addable via dry-run; `pkcs12`'s latest stable is 0.1 (0.2.0-`pre` unusable).

**Alternatives considered**:
- `p12` crate (hjiayz): rejected in favor of RustCrypto `pkcs12` for parity with the other RustCrypto formats and ecosystem auditability.
- Hand-parsing DER/ASN.1: rejected — `der` is already the transitive base; reimplementing BER parsing is error-prone and out of proportion.

### 5. How does the extension read `~/.aws/credentials` when the host only exposes worktree-scoped file reads?

**Decision**: Read the credentials file with plain `std::fs::read_to_string` at the extension's current working directory, resolving `~` via the `HOME`/`USERPROFILE` environment variable. This is safe because `register_extension!` performs `std::env::set_current_dir($PWD)` at startup (documented in Feature 004 research #1), and the WASM host loads the extension as a process with a real filesystem view for the embedded runtime. Parse with the standard INI shape (one AWS profile → `[profile-name]` sections defaulting to `[default]`), honoring an `AWS_PROFILE` selection when present. `Worktree::read-text-file` is unsuitable because `~/.aws` lives outside any worktree.

**Rationale**: The shared credentials file is a user-machine convention AWS expects; reading it directly is the only host-available route. The file is plaintext by AWS design and already covered by the resolution order (inline → env → file); raw key material read from it is redacted at the logging boundary like every other credential.

**Alternatives considered**:
- `Worktree::read-text-file("~/.aws/credentials")`: rejected — worktree-scoped; outside the workspace root.
- `which`/shell-env based discovery: rejected — added indirection with no benefit over the standard path.

### 6. How is the SigV4 canonical request computed without the AWS SDK?

**Decision**: Implement the documented AWS Signature Version 4 process with the RustCrypto primitives — exactly: (1) canonical request (`HTTPMethod\nCanonicalURI\nCanonicalQueryString\nCanonicalHeaders\nSignedHeaders\nHASH(payload)`), (2) string-to-sign with `X-Amz-Date` (`AWS4-HMAC-SHA256\n{timestamp}\n{scope: date/region/service/aws4_request}\nHASH(canonical_request)`), (3) signing key = `HMAC-KEY('AWS4'+secret, date) → HMAC(region) → HMAC(service → 'aws4_request'))`, (4) signature = hex `HMAC(signing_key, string_to_sign)`. Headers added/merged: `Host` (if absent), `x-amz-date`, optionally `x-amz-content-sha256` and `x-amz-security-token`; payload hash always computed from the actual body bytes (present as `Option<Vec<u8>>`). Service-name lowercased and SHA-256-hashed (per SigV4 for S3). Verification path uses AWS's documented test vectors, not live endpoints.

**Rationale**: Signature computation is deterministic and fully specified by AWS; implementing it natively over `sha2`/`hmac` + `chrono` timestamps is small, testable against published vectors, and keeps the extension dependency-light. Region/service come from the `@aws-sign-v4` directive (with `AWS_REGION`/`AWS_DEFAULT_REGION` fallback).

**Alternatives considered**:
- `aws-sigv4` crate: rejected — heavier dependency graph and MSRV posture beyond need; native implementation over verified primitives is ~150 lines and matches vectors.
- Live-signing against a real endpoint: rejected for CI flakiness; used only as an optional manual acceptance check.

### 7. How is the Azure AD token cached for the extension's session?

**Decision**: An in-memory `AzureTokenCache` held on the extension state (`ZedRestClientExtension`), keyed by `(tenant, client_id)`, storing `{ access_token, expires_at }`. On request: if a live entry exists, reuse; else `POST` to `https://login.microsoftonline.com/{tenant}/oauth2/v2.0/token` with `grant_type=client_credentials`, `client_id`, `client_secret`, `scope` — parse the JSON `access_token` + `expires_in` via the existing `serde_json`. When `expires_in` is absent, use a conservative default (e.g. 5 minutes) so we re-fetch rather than risk an expired token (spec edge case). The missing/expired/failed-token path produces a clear error and never logs the secret.

**Rationale**: The host has no KV/secret-storage surface usable here (0.1.0 `KeyValueStore` is only a borrow for `index-docs`, Feature 004 finding #2), so a per-session in-memory cache is both compliant with FR-009 ("for the extension's session lifecycle") and safe. Token fetch uses the same native `http_client::fetch` boundary as request dispatch.

**Alternatives considered**:
- Disk caching: rejected — violates Security (token on disk) and would need unavailable write APIs.
- No caching: rejected — violates FR-009 and SC-004 (no repeated round-trips within `expires_in`).

### 8. How does the unified `AuthProvider` seam integrate with the existing Feature 4 auth and the executor?

**Decision**: Extract a trait-based seam in `src/variables/auth.rs` above the existing sealed `AuthDirective`/`build_authorization_header` logic. Signature (contractual):

```rust
pub trait AuthProvider {
    fn prepare(&self, request: &mut NativeHttpRequest) -> Result<AuthPreparation, ExecutionError>;
}
```

`prepare` runs between resolution and dispatch in `RequestExecution::execute`: it decorates the request (mutate headers / trigger a challenge-aware retry / enqueue a token fetch), returning either a "ready to send" request or a "challenge-follow-up needed" directive. The existing base64 Basic and Bearer path in `build_authorization_header` is preserved as the built-in providers; header-line auth (`Authorization: Basic {{u}}:{{p}}`) keeps working untouched. The `AuthProvider` implementations live in a new `src/auth/` module (see plan structure); the executor and `http::executor` become scheme-agnostic callers.

**Rationale**: FR-010 + spec Key Entity `AuthScheme/AuthProvider` demand a single extensible seam; the existing auth.rs is intrinsically tied to Basic/Bearer, so the trait layer wraps it rather than rewriting the working Feature 4 code paths and their tests.

**Alternatives considered**:
- Extending `AuthDirective` with four more variants: rejected — couples one enum with stateful providers (nc counters, token caches, identity handles) and breaks the extensibility guarantee.
- A match on scheme inside the executor: rejected — rebuilds the coupling T2 explicitly removes.

### 9. Where does Digest's per-credential `nc` counter live, and how is `cnonce` generated?

**Decision**: A `DigestState` owned by the `DigestAuthProvider` instance (per request-block credential context): `nc: u64` per challenge nonce, reset on a new nonce or stale-nonce re-challenge; `cnonce` = 8-byte random hex generated fresh per challenge. `nc` increments monotonically (`00000001`, ...) across requests sharing the same challenge nonce (spec US1 AS3). Randomness uses the same host-provided pseudo-random source as `$guid` in Feature 004 (no `rand` crate; the WASM sandbox forbids OS randomness — hex format correctness, not cryptographic uniqueness, is the requirement).

**Rationale**: RFC 7616 requires a monotonic counter per nonce per credentials; keeping it provider-instance-scoped mirrors the spec's `DigestChallenge`/`DigestAuthProvider` entities and survives multiple requests within the extension session.

**Alternatives considered**:
- Global counter: rejected — wrong when different challenge nonces coexist (counters must be per nonce).
- Regenerating per request: rejected — violates the counter's anti-replay purpose and SC-001 wording.

### 10. How are errors for the four new schemes surfaced, given the existing `ExecutionError` variants?

**Decision**: Extend `ExecutionError` in `src/error_handler.rs` with five additive variants, preserving the existing ones and their Display impls:
- `UnsupportedDigestChallenge(String)` — out-of-scope `algorithm`/`qop` (e.g. SHA-256, `auth-int`), never sending a malformed header (spec US1 AS4 / FR-002).
- `DigestAuthFailed(String)` — stale-nonce re-challenge still 401, malformed challenge, etc.
- `ClientCertError(String)` — missing/mismatched/malformed identity, wrong passphrase (message names the file/path, never the passphrase).
- `AwsCredentialError(String)` — no credentials resolvable from any source, listing the sources attempted (spec US3 AS4); malformed credentials file.
- `TokenFetchError(String)` — Azure token endpoint failure (invalid client credentials, unknown tenant, network) with the secret never included.

**Rationale**: Each scheme has distinct failure modes that map to distinct user-facing guidance; a single generic auth-error variant would flatten the "clear error" requirements in SC-002/SC-003/SC-004. The additive design keeps existing `match` sites compiling (exhaustive matches get `_` arms or are updated in the same task).

**Alternatives considered**:
- Reusing `InvalidAuthDirective`/`AuthorizationError`: rejected — those are parse-time (functional requirement) errors; runtime flow failures need their own names for diagnostics and tests.
- A single `AuthFailed(String)`: rejected — loses the per-scheme specificity the spec's acceptance criteria test.

## Technology Choices

| Choice | Selected | Alternatives Rejected |
|--------|----------|----------------------|
| Digest hashing | `md-5` crate (RustCrypto, WASM-safe) | Clean-room MD5 (error-prone), host callout (none exists) |
| SigV4 hashing | `sha2` + `hmac` (+ `sha1` for service hashing) | `aws-sigv4` crate (heavy), Clean-room SHA/HMAC |
| PEM identity | `pem` crate (jcreekmore/pem-rs v4) | Hand-rolled ASN.1 (`der` overkill risk) |
| PKCS#12 identity | `pkcs12` crate (RustCrypto v0.1) | `p12` crate (ecosystem parity), DER hand-parsing |
| Challenge detection | `WWW-Authenticate` header presence | Status code (unavailable in host API), body echo |
| AWS credentials file | `std::fs` read of `~/.aws/credentials` (INI parse) | `Worktree::read-text-file` (worktree-scoped) |
| Credential caching (Azure) | In-memory cache keyed `(tenant, client_id)` | Disk cache (Security), KV store (off-contract in 0.1.0) |
| Auth seam | `AuthProvider` trait in new `src/auth/` (wraps Feature 4 logic) | Extending `AuthDirective` (couples stateful providers) |
| New error variants | Additive `ExecutionError` variants per scheme | Generic `AuthFailed(String)` (loses specificity) |

## Open Items (deferred to implementation)

- Confirm the exact `HOME`/`USERPROFILE` semantics of the WASM host process so `~/.aws/credentials` resolution is robust on Windows; the darwin/Linux path is `HOME`-based and verified.
- Confirm the shape of a future `zed_extension_api` TLS surface; the `ClientCertAuthProvider`'s attach seam is the documented point to wire the loaded identity into. No host API change is required for 0.1.0 — the seam is dormant.
- Confirm `x-amz-content-sha256` presence policy per service in tests: emit for `s3` and `execute-api`/`dynamodb` acceptance-vector runs, matching the specific assertion vectors used.
- Decide the conservative Azure `expires_in` default constant (planned default 300s) and lock it in a test.

## Conclusion

All Phase 0 unknowns resolved. Four pure-Rust WASM-safe crypto/parse dependencies are added (`md-5`, `sha2`, `hmac`, `sha1`, plus `pem` and `pkcs12` for identities). The host-API constraints are the decisive facts: (1) no HTTP status — Digest detection keys off `WWW-Authenticate`; (2) no TLS attach surface — client certs ship parse/load/validate/redact today with a documented dormant engine seam; (3) worktree-scoped reads — `~/.aws/credentials` is read via `std::fs`; (4) no KV store — Azure cache is in-memory per session. The design closes the FR-010 seam (trait above Feature 4 auth), keeps Feature 4 paths and tests green, and stays fully native (no CLI, no SDK). Deviations are recorded in the plan's Constitution Check and Complexity Tracking.
