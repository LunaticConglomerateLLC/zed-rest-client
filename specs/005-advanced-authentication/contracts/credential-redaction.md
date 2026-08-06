# Contract: Credential Redaction

**Feature**: `005-advanced-authentication`

The single logging/error boundary that guarantees **zero raw secrets** reach logs (FR-012 / SC-006), covering credentials, passphrases, access/secret keys, signatures, and tokens across all four schemes.

## Entry Point

```rust
// src/auth/redactor.rs
pub struct CredentialRedactor { /* patterns: Vec<(String, Matcher)> */ }

impl CredentialRedactor {
    pub fn redact_header(&self, name: &str, value: &str) -> String;  // header-level
    pub fn redact_text(&self, text: &str) -> String;                // error/panel strings
    pub fn is_sensitive_header(&self, name: &str) -> bool;          // for resolution-report display
}
```

## Sensitive header names (`is_sensitive_header`)

| Header (case-insensitive) | Redacted rendering |
|---------------------------|--------------------|
| `Authorization` | `"***"` |
| `Proxy-Authorization` | `"***"` |
| `X-Amz-Security-Token` | `"***"` |
| `X-Amz-Credential` (substring) / `X-Amz-Signature` | `"***"` |
| any header whose name contains `password`, `secret`, `token` (e.g. `x-api-key` pattern) | `"***"` |

## Redaction mapping per scheme

| Scheme | Sensitive material | Redacted in |
|--------|--------------------|-------------|
| Digest | username/password used for HA1; `response` hash | error messages, debug logs |
| Client cert | passphrase; private key material | `ClientCertError` text, debug logs |
| AWS SigV4 | `AWS_SECRET_ACCESS_KEY`; `AWS_SESSION_TOKEN`; signing key; signature | `AwsCredentialError` text, header logs, debug logs |
| Azure AD | `client_secret`; `access_token` | `TokenFetchError` text, cache logs, panel |

## Redaction in error Display

Error messages are constructed from **safe fragments only** at the site of creation (paths, profile names, reasons) and additionally passed through `redact_text` before rendering, so a stray secret embedded in an upstream message is still masked. Secret-shaped tokens (`secret=…`, `passphrase=…`, `client_secret: …`, long token-shaped substrings) are replaced with `"***"`.

## Assertion surface (tests)

- For every scheme's success **and** failure path, a test asserts that the string sent to the log/panel does **not** contain the raw secret value (SC-006).
- The full test suite runs past a log-capability seam that funnels all output through `CredentialRedactor`; a debug-hook test scans a sample of emitted lines for raw values.

## Out of Bounds

- Does **not** encrypt or store credentials (redaction is display-only; storage is out of scope per spec).
- Does **not** intercept non-credential output; it runs only where secret-shaped/header-shaped content can appear.
- Credential-resolution *provenance* (name + source, not value) continues to flow through the existing `ResolutionReport` as in Feature 4.
