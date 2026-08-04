# Contract: AuthProvider Seam

**Feature**: `005-advanced-authentication`

The unified, extensible authentication abstraction (FR-010 / spec Key Entity `AuthScheme/AuthProvider`). Every scheme — including the Feature 4 Basic/Bearer path — implements this trait; the executor and engine are scheme-agnostic.

## Entry Points

```rust
// src/auth/provider.rs
pub enum AuthPreparation {
    Ready,                          // request fully decorated; dispatch once
    ChallengeAwaited,               // digest: dispatch unauthenticated, then re-prepare on challenge
}

pub trait AuthProvider {
    fn scheme_name(&self) -> &str;                       // "digest" | "client-cert" | "aws-sigv4" | "azure-ad" | "basic" | "bearer"
    fn prepare(&self, request: &mut NativeHttpRequest) -> Result<AuthPreparation, ExecutionError>;
}
```

`prepare` receives the fully variable-resolved request (`src/http/client.rs::NativeHttpRequest`) and mutates it in place (headers) or signals `ChallengeAwaited`.

Resolved `NativeHttpRequest` shape (from Feature 003, unchanged):

```rust
pub struct NativeHttpRequest {
    pub method: ZedMethod,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub follow_redirects: bool,
}
```

## Integration Point

```rust
// src/executor.rs — inside RequestExecution::execute, after resolution, before http dispatch
let prep = provider.prepare(&mut native_request)?;         // matches on provider
match prep {
    AuthPreparation::Ready => { execute_native_limited(...) }
    AuthPreparation::ChallengeAwaited => {
        // dispatch unauth; if WWW-Authenticate includes a Digest challenge, parse +
        // re-prepare + re-dispatch (max 1 automatic retry per challenge)
    }
}
```

The challenge-aware loop lives here/at the `http/executor` boundary; response **status is not available** from the host — challenge detection keys off the `WWW-Authenticate` response header (see [`research.md`](../research.md) #1).

## Provider table

| scheme_name | Directive | Provider module | Preparation |
|-------------|-----------|-----------------|-------------|
| `basic` | `@auth basic <u> <p>` / `Authorization:` header | Feature 4 `variables/auth.rs` (wrapped) | `Ready` (single header) |
| `bearer` | `@auth bearer <t>` / `Authorization:` header | Feature 4 (wrapped) | `Ready` |
| `digest` | `@auth digest` | `auth/digest.rs` | `ChallengeAwaited` |
| `client-cert` | `@cert` + `@cert-pass` | `auth/client_cert.rs` | `Ready` (attach seams when host TLS API exists) |
| `aws-sigv4` | `@aws-sign-v4 <region> <service>` | `auth/aws_sigv4.rs` + `auth/aws_credentials.rs` | `Ready` (signs headers) |
| `azure-ad` | `@azure-ad <tenant> <client_id> <client_secret>` | `auth/azure_ad.rs` | `Ready` (Bearer token from cache/fetch) |

## Mapping Rules

- Exactly **one** provider per request block; the last `@`-auth directive wins (matching Feature 4 `@auth` precedence).
- Explicit `Authorization: <scheme> ...` header lines remain plain headers — resolution fills them; they are not routed through the trait (Feature 4 behavior preserved).
- Provider `prepare` must never emit raw credentials: all header values, passphrase args, and error strings pass through `CredentialRedactor` (CL-6).
- A provider may reference `{{var}}` values; these are resolved by the Feature 4 resolver *before* `prepare` runs (FR-011).

## Error Mapping

| Condition | Variant |
|-----------|---------|
| Malformed directive / bad arg count | `InvalidAuthDirective` (existing) |
| Undefined credential variable | `UndefinedVariable` (existing resolver path) |
| Provider-specific runtime failure | scheme variants (see [`digest.md`](./digest.md), [`client-certs.md`](./client-certs.md), [`aws-sigv4.md`](./aws-sigv4.md), [`azure-ad.md`](./azure-ad.md)) |

## Out of Bounds

- Does **not** reimplement Feature 4 Basic/Bearer — the trait wraps `build_authorization_header`/`AuthDirective`.
- Does **not** change request URL/method/body semantics; it decorates the ready-to-send request.
- Does **not** perform OpenAPI validation (future feature; providers are orthogonal decoration).
