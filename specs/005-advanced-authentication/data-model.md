# Data Model: Advanced Authentication (Digest, SSL Certs, AWS SigV4, Azure AD)

**Feature**: `005-advanced-authentication`
**Phase**: 1 (design)
**Date**: 2026-08-03

> This document defines the new entities, fields, relationships, validation rules, and state transitions for the feature. It extends the Feature 001–004 entities (`HttpRequest` gains new `@`-directive fields; `ExecutionError` gains auth-scheme variants; the Feature 3 native engine and Feature 4 variables/auth engine are consumed unchanged).

## Entities

### 1. AuthProvider (NEW trait — `src/auth/provider.rs`)

The unified, extensible authentication seam (FR-010 / spec Key Entity `AuthScheme/AuthProvider`).

| Field | Type | Notes |
|-------|------|-------|
| `scheme_name` | `String` | `digest`, `client-cert`, `aws-sigv4`, `azure-ad`, `basic`, `bearer` |
| `provider` | `Box<dyn AuthProvider>` | the per-scheme implementation |

**Trait contract** (see [`contracts/auth.providers.md`](./contracts/auth.providers.md)):

```rust
pub trait AuthProvider {
    fn prepare(&self, request: &mut NativeHttpRequest) -> Result<AuthPreparation, ExecutionError>;
}
```

**AuthPreparation**: decorated request-ready form.

| Variant | Meaning |
|---------|---------|
| `Ready` | request is fully decorated (headers set) and can be dispatched once |
| `ChallengeAwaited` | digest — dispatch unauthenticated, then re-prepare on the challenge |

**Relationships**: Consumed by `RequestExecution::execute` (src/executor.rs) after variable resolution and before `http::executor` dispatch. A request carries **zero or one** `AuthProvider`.
**State transitions**: see per-provider entities.

### 2. DigestState (NEW — `src/auth/digest.rs`)

Per-credentials, per-challenge-nonce bookkeeping (spec `DigestChallenge` Key Entity; US1 AS3).

| Field | Type | Notes |
|-------|------|-------|
| `realm` | `String` | from challenge |
| `nonce` | `String` | from challenge |
| `opaque` | `Option<String>` | echoed back when present |
| `qop` | `Qop` | `Auth` (only supported) |
| `algorithm` | `DigestAlgorithm` | `Md5` (only supported) |
| `cnonce` | `String` | fresh random hex per challenge, regenerated on `stale=true` re-challenge |
| `nc` | `u64` | monotonic per nonce: 00000001, 00000002, … |
| `challenge_source` | `ChallengeSource` | `Initial` / `StaleRechallenge` |

**Relationships**: Owned by `DigestAuthProvider`, which also holds resolved username/password.
**Validation**: `algorithm`/`qop` outside the supported set → `UnsupportedDigestChallenge` (never a malformed header; US1 AS4).

### 3. ClientIdentity (NEW — `src/auth/client_cert.rs`)

A loaded, format-agnostic TLS identity (spec `ClientIdentity` Key Entity; FR-004).

| Field | Type | Notes |
|-------|------|-------|
| `cert_chain` | `Vec<PemPart>` / `Vec<u8>` | certificate blocks (PEM or PKCS#12-derived) |
| `private_key` | `PrivateKey` | decrypted key (PKCS#12 `SafeBag` or PEM key block) |
| `source` | `IdentitySource` | `Pkcs12 { path }` / `Pem { cert_path, key_path }` / `PemCombined { path }` |
| `passphrase_resolved` | `bool` | whether a variable passphrase was applied |

**Relationships**: Produced by `ClientCertAuthProvider`; carries the *dormant attach seam* — the engine consumes it the moment a host TLS API exists.
**Validation rules** (FR-005): missing file → `ClientCertError`; PKCS#12 with no private key / mismatched PEM key/cert → error **before any request is sent**; wrong passphrase → clear error naming the path, never the passphrase.

### 4. AwsCredentials (NEW — `src/auth/aws_credentials.rs`)

Resolvable signing credentials (spec `AwsCredentials` Key Entity; FR-006/FR-007).

| Field | Type | Notes |
|-------|------|-------|
| `access_key_id` | `String` | |
| `secret_access_key` | `String` | redacted at log boundary |
| `session_token` | `Option<String>` | → `x-amz-security-token` when present |
| `region` | `String` | directive; `AWS_REGION`/`AWS_DEFAULT_REGION` fallback |
| `service` | `String` | `s3` / `execute-api` / `dynamodb` (lowercased) |
| `source` | `CredentialSource` | `Inline { }` / `Environment { }` / `CredentialFile { profile }` |

**Resolution order (fixed, FR-007)**: (1) inline request config → (2) `AWS_ACCESS_KEY_ID`/`AWS_SECRET_ACCESS_KEY`/`AWS_SESSION_TOKEN`/`AWS_REGION` process env → (3) `~/.aws/credentials` shared file honoring `AWS_PROFILE` (default `default`). All sources attempted and listed when none resolve → `AwsCredentialError` blocks execution (US3 AS4). IAM roles / instance metadata out of scope.

### 5. AwsSigningContext (NEW — `src/auth/aws_sigv4.rs`)

The computed SigV4 inputs (spec `AwsSigningContext` Key Entity; FR-006).

| Field | Type | Notes |
|-------|------|-------|
| `canonical_request` | `String` | `METHOD\nCanonicalURI\nCanonicalQuery\nCanonicalHeaders\nSignedHeaders\nhash(payload)` |
| `string_to_sign` | `String` | `AWS4-HMAC-SHA256\ntimestamp\nscope\nhash(canonical_request)` |
| `signing_key` | `[u8; 32]` | HMAC key derived from secret + date + region + service + `aws4_request` |
| `signature` | `String` | hex HMAC of string_to_sign |
| `x_amz_date` | `String` | `%Y%m%dT%H%M%SZ` UTC |
| `signed_headers` | `Vec<String>` | canonical header names sent with the request |
| `payload_hash` | `String` | always from actual body bytes (`Option<Vec<u8>>`) |

**Relationship**: Consumed by `AwsSigV4AuthProvider::prepare` to decorate `Authorization` + `x-amz-date` (+ `x-amz-security-token`).

### 6. AzureTokenCache / AzureToken (NEW — `src/auth/azure_ad.rs`)

Session-lived token store (spec `AzureToken` Key Entity; FR-008/FR-009).

| Field | Type | Notes |
|-------|------|-------|
| `key` | `(String tenant, String client_id)` | cache key |
| `access_token` | `String` | redacted at log boundary |
| `expires_at` | `chrono::DateTime<Utc>` | from `expires_in`; conservative 300s default if absent |
| `scope` | `String` | sent with the token request |

**Relationships**: Held on `ZedRestClientExtension` state (in-memory, per-session). Read by `AzureAdAuthProvider` on each request: live entry → reuse (SC-004: zero extra round-trips); expired/missing → fetch.
**State transitions**:
```
Empty ──[token fetch ok]──► Cached(expires_at)
Cached ──[expires_at passed]──► Expired ──[fetch ok]──► Cached(new)
Cached/Expired ──[fetch fails]──► Error(TokenFetchError)  [cache entry retained until expiry only]
```

### 7. CredentialRedactor (NEW — `src/auth/redactor.rs`)

The single logging boundary (spec `CredentialRedactor` Key Entity; FR-012 / SC-006).

| Field | Type | Notes |
|-------|------|-------|
| `patterns` | `Vec<RedactionPattern>` | credential-bearing header names + secret-like value shapes |

| Method | Behavior |
|--------|----------|
| `redact_header(&self, name, value) -> String` | `Authorization`, `Proxy-Authorization`, `X-Amz-Security-Token`, cert passphrase args, `client_secret`/`password` → `"***"` |
| `redact_error(&self, message) -> String` | replaces secret-shaped substrings (`secret=…`, `passphrase=…`) with `"***"` |

**Relationships**: Applied at every dispatch/log boundary in `executor.rs`, `http/executor.rs`, provider `.prepare` paths, and error Display when needed.

### 8. HttpRequest (extended — `src/request_parser.rs`)

New fields added by this feature (alongside the existing `auth: Option<AuthDirective>`).

| Field | Type | Notes |
|-------|------|-------|
| `auth_provider: Option<Box<dyn AuthProvider>>` | trait object | **NEW** — produced by `@auth digest` / `@cert` / `@aws-sign-v4` / `@azure-ad` parsing at parse time; carries resolved-or-deferred config |

The raw directive config is parsed via the existing `parse_declaration_line`/`parse_auth_line` extension point; *credentials may still contain `{{var}}` refs* resolved by the Feature 4 resolver at execution time (FR-011). Existing `headers: HashMap` and `auth: Option<AuthDirective>` unchanged — explicit `Authorization: Basic {{u}}:{{p}}` header lines keep working untouched.

### 9. ExecutionError (extended — `src/error_handler.rs`)

| New variant | Condition / message shape |
|-------------|---------------------------|
| `UnsupportedDigestChallenge(String)` | unsupported `algorithm`/`qop` (SHA-256, `auth-int`) — must never send a malformed header |
| `DigestAuthFailed(String)` | stale-nonce re-challenge still 401 / malformed challenge |
| `ClientCertError(String)` | missing/mismatched/malformed identity, wrong passphrase (names path, never passphrase) |
| `AwsCredentialError(String)` | no credentials resolvable from any source (lists the sources attempted) / malformed credential file |
| `TokenFetchError(String)` | Azure token endpoint failure (invalid client creds, unknown tenant, network); secret never included |

All derive `Debug, Clone, PartialEq` and get Display impls and tests in the same task.

## Validation Rules

- **Digest challenge**: realm + nonce required; `qop="auth"` + `algorithm="MD5"` supported; anything else → `UnsupportedDigestChallenge`; `nc` ≥ 1 and monotonic per nonce; `cnonce` regenerated per challenge; `stale=true` → one re-challenge (reset `cnonce`, keep/increment appropriately per RFC).
- **Client certs**: path must exist and parse (`pkcs12`/`pem`); PKCS#12 bundle must contain a private key; PEM key/cert must match; passphrase only from variables — never hardcoded, never logged.
- **AWS SigV4**: payload hash always from actual bytes; `x-amz-date` present; `x-amz-security-token` only when session token exists; credentials resolvable inline → env → file; otherwise blocked.
- **Azure**: cache keyed `(tenant, client_id)`; default 300s expiry when `expires_in` missing; re-fetch on expiry; secret/raw token never logged.
- **Redaction**: any credential-bearing value reaching logs renders as `"***"` (asserted by tests, SC-006).

## State Transitions

### Authenticated request dispatch (unified, per provider)

```
Parse file ──► HttpRequest (+ auth_provider via @-directive)
  │
  ▼
Resolve variables (Feature 4 engine) — blocked on undefined
  │
  ▼
provider.prepare(&request)
  ├─ Ready ──────────────► dispatch (http::executor fetch)
  └─ ChallengeAwaited ───► dispatch unauthenticated
                              ├─ WWW-Authenticate: Digest present ──► re-prepare (max 1 retry) ──► dispatch
                              └─ no challenge ──► done (auth not needed)
  │
  ▼
CredentialRedactor applied on every log/error emission (FR-012)
```

### Digest nc lifecycle

```
Challenge(Initial, nonce=N) ──► cnonce + nc=00000001 ──► dispatch
  └─ 401 + stale=true (nonce=N) ──► cnonce' + nc=00000002 ──► dispatch (≤1 retry)
  └─ 401 with new nonce M ──► fresh state (nc reset per nonce M)
```

### Client cert attach seam (dormant)

```
Loaded identity (PKCS#12|PEM) ──validated──► held on provider
  └─ [host TLS API available] ──► attach before handshake (future)
  └─ surface failures as ClientCertError before dispatch (today)
```

### ExecutionStatus (unchanged from Features 001-004)

`Pending ─► InProgress ─► Completed` / `Failed` / `Cancelled` — unchanged; blocked auth-resolution failures set `Failed` with the scheme's error variant.

## Color-Coding — immutable mappings (unchanged)

No new color-coding beyond Feature 003's status-color mapping; redacted auth events render as plain terminal text with the `"***"` placeholder and scheme-tagged headers in yellow.
