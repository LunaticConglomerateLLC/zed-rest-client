# Contract: Digest Authentication (RFC 7616)

**Feature**: `005-advanced-authentication`

RFC 7616 Digest auth with `qop="auth"` + `algorithm="MD5"` as the baseline. 401 interception is keyed on the `WWW-Authenticate` response header (the host exposes no HTTP status — see [`research.md`](../research.md) #1).

## Entry Points

```rust
// src/auth/digest.rs
pub struct DigestAuthProvider { /* username, password, state: DigestState */ }

impl DigestAuthProvider {
    pub fn new(username: String, password: String) -> Self;
    pub fn handle_challenge(&mut self, challenge: &str, method: &str, uri: &str) -> Result<String, ExecutionError>;
}
```

`handle_challenge` returns the `Authorization: Digest` header value (everything after the scheme), given the raw `WWW-Authenticate` challenge string plus the request method and URI.

## Directive

| Directive | Grammar | Example |
|-----------|---------|---------|
| `@auth digest` | zero args (credentials follow via variables) | `@auth digest` with `username`/`password` env vars |

Parsed in `request_parser.rs` alongside the existing `@auth` schemes. Credentials may be `{{var}}` references resolved at execution time.

## Header construction

```
Authorization: Digest
    username="...",
    realm="...",
    nonce="...",
    uri="...",
    qop=auth,
    algorithm=MD5,
    response="<hex>",
    nc=00000001,
    cnonce="<hex>"
```

- `response` (RFC 7616 §3.4): `MD5(HA1:nonce:nc:cnonce:qop:HA2)` where `HA1 = MD5(username:realm:password)` and `HA2 = MD5(method:uri)` for `qop=auth`.
- `nc` is a 8-hex zero-padded monotonic counter per challenge nonce (00000001, 00000002, …) reset on a new nonce.
- `cnonce` is a fresh 8-byte random hex per challenge, regenerated on a `stale=true` re-challenge.
- `opaque` from the challenge is echoed when present.
- Challenge params are comma-separated `key=value` chunks supporting double-quoted values (realm, nonce, opaque, qop, algorithm); `qop` may arrive as a quote-comma list — only `"auth"` is honored.

## Interception flow

```
dispatch unauth → response headers
  ├─ no WWW-Authenticate / no Digest ──► finish (auth not needed)
  └─ WWW-Authenticate: Digest ... ──► parse challenge
        ├─ unsupported algorithm/qop ──► UnsupportedDigestChallenge (never malformed header)
        └─ supported ──► compute header ──► re-dispatch (max 1 automatic retry per challenge)
              └─ still 401/challenge ──► DigestAuthFailed (stale-nonce re-challenge also ≤1 retry)
```

## Mapping Rules

| Challenge item | Parsing rule | Behavior |
|----------------|--------------|----------|
| `realm` | quoted string (required) | embedded in header |
| `nonce` | quoted string (required) | embedded in header; nonce counter key |
| `qop` | `"auth"` (or quote-comma list) | supported → `qop=auth`; else unsupported error |
| `algorithm` | `MD5` default, `MD5-sess` not supported | `algorithm=MD5`; else unsupported error |
| `opaque` | optional quoted | echoed verbatim |
| `stale` | `true`/`false` | `true` → one re-challenge (new `cnonce`) |

**Known-answer tests**: RFC 7616 §3.5 (username `Mufasa`, realm `testrealm@host.com`, password `Circle Of Life`, method `GET`, uri `/dir/index.html`, nonce per RFC, cnonce `0a4f113b`, `nc=00000001`) → `response` equals the RFC-printed value; reproduced as a unit vector.

## Error Mapping

| Condition | Variant | User message shape |
|-----------|---------|--------------------|
| Unsupported `algorithm` / `qop` | `UnsupportedDigestChallenge(String)` | `Unsupported digest challenge: {item} is not supported (baseline is qop="auth" + algorithm="MD5").` |
| Malformed challenge (missing realm/nonce) | `DigestAuthFailed(String)` | `Invalid digest challenge from server: {reason}.` |
| Re-challenge still fails (stale or otherwise) | `DigestAuthFailed(String)` | `Digest authentication failed after retry: {reason}.` |
| Undefined credential variable | `UndefinedVariable` (resolver) | standard undefined message |

## Out of Bounds

- `algorithm=SHA-256` / `SHA-256-sess` and `qop=auth-int` are follow-ups and must produce `UnsupportedDigestChallenge`, never a malformed header.
- No credential or challenge value is ever logged raw (`CredentialRedactor` applies at the header boundary, CL-6).
