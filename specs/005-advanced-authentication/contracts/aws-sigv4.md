# Contract: AWS Signature v4 + Credential Resolution

**Feature**: `005-advanced-authentication`

AWS Signature Version 4 request signing and the fixed credential-resolution chain (FR-006/FR-007).

## Entry Points

```rust
// src/auth/aws_sigv4.rs
pub struct AwsSigV4AuthProvider { /* credentials: AwsCredentials, req_method, req_uri, req_headers, payload_hash */ }
pub fn sign(canonical_request: &str, string_to_sign: &str, signing_key: &[u8]) -> String; // hex HMAC-SHA256

// src/auth/aws_credentials.rs
pub enum CredentialSource { Inline {}, Environment {}, CredentialFile { profile: String } }
pub fn resolve_credentials(inline: Option<&str>, ...) -> Result<AwsCredentials, ExecutionError>; // chain below
```

`AwsSigV4AuthProvider::prepare` computes `AwsSigningContext` (see [`data-model.md`](../data-model.md) §5) and decorates the request headers in place.

## Directive

| Directive | Grammar | Example |
|-----------|---------|---------|
| `@aws-sign-v4 <region> <service> [profile]` | region + service required; optional profile for file fallback | `@aws-sign-v4 us-east-1 s3` |

Register/service also fall back to `AWS_REGION`/`AWS_DEFAULT_REGION` when omitted from the directive. Credentials are **never** inline in the directive — they resolve through the chain (or via `{{vars}}`).

## Credential resolution order (FR-007, fixed)

| # | Source | Keys | Notes |
|---|--------|------|-------|
| 1 | Inline request config | `@aws-sign-v4` + `{{aws_access_key_id}}`/`{{aws_secret_access_key}}`/`{{aws_session_token}}` variables | inline/config wins (mirrors Feature 4 precedence) |
| 2 | Process environment | `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_SESSION_TOKEN`, `AWS_REGION` | `std::env::var` |
| 3 | Shared credentials file | `~/.aws/credentials` (INI, `[profile]` sections); honors `AWS_PROFILE` or directive profile (fallback `[default]`) | read via `std::fs` from extension CWD (see [`research.md`](../research.md) #5) |

All sources attempted and listed if none resolve → `AwsCredentialError` blocks execution with `No AWS credentials resolvable (tried: inline, environment, ~/.aws/credentials[default]).` (US3 AS4). IAM roles / instance metadata are out of scope.

## Signing algorithm (FR-006, AWS SigV4 spec)

1. **Canonical request**: `{METHOD}\n{CanonicalURI}\n{CanonicalQueryString}\n{CanonicalHeaders}\n{SignedHeaders}\n{hex sha256(payload)}` — payload hash always from the **actual body bytes** (`Option<Vec<u8>>`); URI path normalized (`%3A`-style) per SigV4 rules.
2. **String to sign**: `AWS4-HMAC-SHA256\n{x-amz-date}\n{date}/{region}/{service}/aws4_request\n{hex sha256(canonical_request)}`.
3. **Signing key**: `HMAC_SHA256(HMAC_SHA256(HMAC_SHA256(HMAC_SHA256("AWS4"+secret_access_key, date), region), service), "aws4_request")`.
4. **Signature**: `hex(HMAC_SHA256(signing_key, string_to_sign))`.

Header output:

```
x-amz-date: 20260803T120000Z
Authorization: AWS4-HMAC-SHA256 Credential={AKID}/{scope}, SignedHeaders={list}, Signature={hex}
x-amz-security-token: {session_token}        (only when a session token is present)
x-amz-content-sha256: {payload hash}          (for s3; emitted for vector-matching services per test config)
```

Also ensures `Host` is present (added from URL when missing). Service supported: `s3`, `execute-api`, `dynamodb` (service name lowercased and SHA-1-hashed where SigV4 requires, e.g. S3).

## Mapping Rules

| Condition | Error | Message shape |
|-----------|-------|---------------|
| No credentials from any source | `AwsCredentialError` | lists sources attempted (above) |
| Malformed credentials file (INI) | `AwsCredentialError` | `Malformed AWS credentials file at "{path}": {detail}.` |
| Requested profile not found | `AwsCredentialError` | `AWS profile "{p}" not found in {path}.` |
| Undefined variable credential | `UndefinedVariable` (resolver) | standard undefined message |

**Known-answer tests**: AWS SigV4 documentation vectors (e.g. the "GET /test.txt" example) asserted byte-for-byte; additional vectors for `execute-api` and `dynamodb` canonical-request shapes.

## Out of Bounds

- No live AWS dependency in CI (vectors + mock validator); live signing is an optional manual acceptance check.
- IAM roles, instance metadata, EC2/ECS credential providers: out of scope (spec Assumptions).
- Key material (access key, secret, session token, signature inputs) never logged (`CredentialRedactor`, CL-6).
- Does **not** mutate the request URL/method; only decorates headers.
