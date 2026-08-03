# Contract: Authentication

**Feature**: `004-variables-auth`

How requests express Basic and Bearer auth, and how they become `Authorization` headers natively.

## Entry Points

```rust
// src/variables/auth.rs
pub enum AuthDirective {
    Basic { username: String, password: String }, // may contain {{var}} refs, resolved with the request
    Bearer { token: String },                     // may contain {{var}} refs
}
```

Parsed by a new `request_parser.rs` step for `@auth <scheme> <args>` lines preceding a request block; equivalently, plain `Authorization: Basic {{u}}:{{p}}` header lines are supported with no parsing (the header is a normal header that resolution fills in).

```rust
// src/variables/auth.rs
pub fn build_authorization_header(
    directive: &AuthDirective,
    resolver: &VariableResolver,
    scopes: &ResolutionScopes,
) -> Result<Option<(String, String)>, ExecutionError>
```

Returns `Some(("Authorization", value))` for the directive, or `None` for `AuthDirective::None`.

## Mapping Rules

### Syntax parsing (`@auth`)

| Directive | Grammar | Example |
|-----------|---------|---------|
| `@auth basic <username> <password>` | two args after scheme | `@auth basic {{admin}} {{s3cret}}` |
| `@auth bearer <token>` | one arg | `@auth bearer {{token}}` |
| `@auth none` | zero args | `@auth none` (clears any) |

Wrong arg count or an unknown scheme → `InvalidAuthDirective`.

### Header construction

| Scheme | Header value | Notes |
|--------|--------------|-------|
| Basic | `Basic {base64("{username}:{password}")}` | RFC-4648 std alphabet, `=` padded; ASCII-only input (non-ASCII → error) |
| Bearer | `Bearer {token}` | token inserted as resolved |
| None | (no header) | any user-written `Authorization` header is untouched |

Args are resolved via `{{var}}` through the resolver before encoding; an undefined variable → `UndefinedVariable`, blocking execution (US5 AS4).

### Base64 (pure, `auth.rs`)

`A–Z a–z 0–9 + /`, 4-char groups, `=` padding to multiple of 4. Reference vectors pinned in tests: `admin:s3cret` → `YWRtaW46czNjcmV0` (the spec's own SC-006 example).

## Error Mapping

| Condition | Error | User message |
|-----------|-------|--------------|
| Unknown scheme / bad arg count | `InvalidAuthDirective` | as above |
| Undefined credential variable | `UndefinedVariable` | standard undefined message |
| Non-ASCII Basic input | `InvalidAuthDirective` | `Basic auth requires ASCII username/password.` |

## Out of Bounds

- Does **not** store or persist credentials (transient header only; variables remain the source of truth).
- Does **not** implement Digest/OAuth2/SigV4 (spec out-of-scope).
- Does **not** touch the existing HTTP engine — the final `Authorization` header travels as an ordinary header through `http::client`.
