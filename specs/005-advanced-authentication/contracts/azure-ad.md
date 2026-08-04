# Contract: Azure AD / Microsoft Identity Platform (Client Credentials) + Token Cache

**Feature**: `005-advanced-authentication`

OAuth 2.0 Client Credentials flow against `login.microsoftonline.com` with a per-session in-memory token cache (FR-008/FR-009).

## Entry Points

```rust
// src/auth/azure_ad.rs
pub struct AzureAdAuthProvider {
    pub cache: Rc<RefCell<AzureTokenCache>>,     // shared per session (held on extension state)
    pub tenant: String,
    pub client_id: String,
    pub client_secret: String,                    // variable-resolved; redacted at log boundary
    pub scope: Option<String>,                    // optional, appended to the token request
}

impl AzureAdAuthProvider {
    pub fn token(&mut self) -> Result<String, ExecutionError>; // cached or fetched
}

pub struct AzureTokenCache { entries: HashMap<(String, String), AzureToken> } // key = (tenant, client_id)
```

`token()` returns the access token; `prepare` (via `AuthProvider`) injects `Authorization: Bearer {token}`.

## Directive

| Directive | Grammar | Example |
|-----------|---------|---------|
| `@azure-ad <tenant> <client_id> <client_secret> [scope]` | tenant + client_id + client_secret required; optional scope | `@azure-ad {{tenant}} {{client_id}} {{client_secret}}` |

Credentials may be `{{var}}` references resolved at execution time (FR-011). A malformed directive (wrong arg count) → `InvalidAuthDirective`.

## Token endpoint call

```
POST https://login.microsoftonline.com/{tenant}/oauth2/v2.0/token
Content-Type: application/x-www-form-urlencoded

grant_type=client_credentials
client_id={client_id}
client_secret={client_secret}
scope={scope: default "https://graph.microsoft.com/.default"}
```

Performed via the same native `http_client::fetch` boundary as dispatch (headers + body). Response JSON parsed with `serde_json`: `access_token` + `expires_in` (seconds). Missing `expires_in` → conservative default of **300s** so the token is re-fetched rather than risk an expired reuse (spec edge case).

## Caching rules (FR-009 / SC-004)

| Situation | Behavior |
|-----------|----------|
| Cache hit, token live (`expires_at > now`) | reuse; **zero** extra token round-trips |
| Cache miss / token expired | fetch fresh, store with new `expires_at` |
| Token fetch / parse failure | `TokenFetchError` surfaced; secret never in message or logs |
| Cache live entry from a previous failed fetch | entry retained until its `expires_at` only |

Cache lives for the extension's session lifecycle (held on `ZedRestClientExtension`), keyed by `(tenant, client_id)`. There is no cross-session persistence (host has no usable KV surface — [`research.md`](../research.md) #7).

## Mapping Rules

| Condition | Error | Message shape |
|-----------|-------|---------------|
| Token endpoint HTTP/network failure | `TokenFetchError` | `Azure AD token request failed: {classify(raw)}.` |
| Non-2xx / error JSON (`error`/`error_description`) | `TokenFetchError` | `Azure AD token request rejected: {error_description}.` |
| Malformed success JSON (no `access_token`) | `TokenFetchError` | `Azure AD token response missing access_token.` |
| Undefined credential variable | `UndefinedVariable` (resolver) | standard undefined message |

The raw HTTP error string is classified via `src/http/error.rs::classify`; the `client_secret` never appears in any message or log (redacted as `"***"`).

## Out of Bounds

- Authorization code flow, PKCE, interactive MFA, refresh-token rotation: out of scope (spec Assumptions).
- Live tenant endpoints are not CI dependencies — a local mock OAuth2 token endpoint is used for cache/flows tests (SC-004).
- Does **not** persist tokens to disk; does **not** log `access_token` or `client_secret` (CL-6).
