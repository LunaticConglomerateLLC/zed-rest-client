# Quickstart: Advanced Authentication (Digest, SSL Certs, AWS SigV4, Azure AD)

**Feature**: `005-advanced-authentication`

A validation guide proving the four authentication methods work end-to-end. References detailed definitions in [`data-model.md`](./data-model.md) and contracts in [`contracts/`](./contracts/) rather than duplicating them.

## Prerequisites

- Zed with the `zed-rest-client` extension loaded (build: `cargo build --target wasm32-wasip1`).
- Rust toolchain + `cargo test` for the unit-test validation path.
- For manual scenarios: reachable endpoints (httpbin.org) only if available; otherwise use the local mocks described below.
- Existing features: variables engine + Basic/Bearer auth (Feature 4) and native engine (Feature 3) — this feature consumes them.

## Build & Load

```bash
cargo build --target wasm32-wasip1 --release
# Load the extension in Zed; open a .http file in the workspace.
/check-tools   # confirm native mode is active
```

## Test Suite (validation before manual run)

```bash
cargo test --lib        # existing modules (regression) + new auth/* suites
cargo test --tests      # integration + contract
```

Expected: all tests green, including: RFC 7616 digest vectors (incl. `Mufasa` known-answer), `cnonce`/`nc` monotonicity, PKCS#12 + PEM fixture identity loads and failure modes, AWS SigV4 test vectors for `s3`/`execute-api`/`dynamodb`, AWS credential resolution order inline → env → file with profile, Azure mock-token flow including cache hit/expiry/re-fetch, and redaction assertions (SC-005: ≥90% coverage on the `src/auth/` module per SC-005 / 90% Rule).

## Manual Scenarios

### 1. Digest auth challenge → automatic retry (US1)

```http
### Digest
@auth digest
GET https://httpbin.org/digest-auth/admin/s3cret HTTP/1.1
```
with `username=admin`, `password=s3cret` in the active environment.
- Run `Send Request`.
- **Expected**: first dispatch receives a `WWW-Authenticate: Digest` challenge; the provider computes the `Authorization: Digest` header with `nc=00000001` and a fresh `cnonce`, re-dispatches (max 1 retry), and the response body echoes the authenticated user. Run again: `nc=00000002` (SC-001, US1 AS1–3).

### 2. Unsupported digest challenge (US1 AS4)

Point the same `@auth digest` request at a server issuing `algorithm="SHA-256"` / `qop="auth-int"`.
- **Expected**: blocked with `Unsupported digest challenge` — no malformed header is ever sent.

### 3. Client certificate load + validate (US2)

```http
### Mutual TLS
@cert ./fixtures/certs/client.pfx
@cert-pass {{cert_pass}}
GET https://mutual-tls-server.local/secure HTTP/1.1
```
- **Expected** (parse/load/validate path): identity loads from PKCS#12 (or paired/combined PEM) with the variable-resolved passphrase; any missing/mismatched/malformed identity blocks with a clear `ClientCertError` naming the path, never the passphrase (FR-005). Mutual-TLS **attach** is pending a host TLS API; the validation/fail-fast behavior is testable today via the fixture-driven unit suite.
- Remove `@cert-pass` on a keyed cert → **Expected**: `ClientCertError` (bad/missing passphrase), no handshake attempt (FR-004).

### 4. SigV4 signing (US3)

```http
### S3 Put
@aws-sign-v4 us-east-1 s3
PUT https://bucket.s3.us-east-1.amazonaws.com/key HTTP/1.1
x-amz-content-sha256: {{payload_hash}}
```
with `AWS_ACCESS_KEY_ID`/`AWS_SECRET_ACCESS_KEY` set in the environment (or `~/.aws/credentials` for fallback, honoring a profile).
- **Expected**: `Authorization: AWS4-HMAC-SHA256 Credential=…/SignedHeaders=…/Signature=…`, `x-amz-date` present, `x-amz-security-token` only when a session token exists — matching AWS's canonical-request format (SC-003; verified against AWS vectors in the unit suite, not live AWS).

### 5. Azure AD client credentials + cache (US4)

```http
### Azure Token
@azure-ad {{tenant}} {{client_id}} {{client_secret}}
GET https://graph.microsoft.com/v1.0/me HTTP/1.1
```
with tenant/client/secret variables in the active environment.
- **Expected**: a token is fetched from `login.microsoftonline.com/{tenant}/oauth2/v2.0/token` and injected as `Authorization: Bearer <token>`; a second send within `expires_in` reuses the cache with **no** additional token round-trip; once expired, a fresh token is fetched automatically (SC-004, US4 AS1–3).
- Against invalid credentials/tenant → **Expected**: `TokenFetchError`; the secret never appears in logs.

### 6. Redaction (FR-012 / SC-006)

Trigger debug logging during scenarios 1–5.
- **Expected**: `Authorization`, `X-Amz-Security-Token`, `client_secret`, and passphrases render only as `"***"` — zero raw secrets in any output line.

## Definition of Done

- [ ] Scenarios 1, 2 pass (Digest: challenge flow, unsupported-challenge guard).
- [ ] Scenario 3 passes (client-cert load/validate + fail-fast, dormant attach seam documented).
- [ ] Scenarios 4, 5 pass (SigV4 canonical format + credential chain; Azure token + cache semantics).
- [ ] Scenario 6 passes (redaction), and the whole run produces 0 raw secrets.
- [ ] `cargo test` green with `src/auth/` coverage ≥90% (SC-005).
- [ ] No CLI delegation, no SDK dependency, no raw credential logged (Native Integration / Security).
