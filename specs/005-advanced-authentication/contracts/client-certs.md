# Contract: SSL Client Certificates (mutual TLS)

**Feature**: `005-advanced-authentication`

Load and validate client certificate identities for mutual TLS from PKCS#12 (`.pfx`/`.p12`) and PEM (`.crt`/`.pem` + `.key`, or combined PEM). **Attach note**: the `zed_extension_api` 0.1.0 `fetch()` exposes no TLS configuration surface, so the loaded identity is validated and held at a dormant engine seam until a host TLS API exists (see [`research.md`](../research.md) #3). Missing/mismatched identities block execution with a clear error today (FR-005).

## Entry Points

```rust
// src/auth/client_cert.rs
pub struct ClientCertAuthProvider { /* identity: Option<LoadedIdentity>, passphrase: Option<String> */ }

pub enum IdentitySource {
    Pkcs12 { path: String },
    Pem { cert_path: String, key_path: String },
    PemCombined { path: String },
}

impl ClientCertAuthProvider {
    pub fn from_directives(cert: String, cert_pass: Option<String>) -> Self; // + load() validation step
    pub fn load(&mut self) -> Result<(), ExecutionError>;                     // FR-005: fail fast before any request
}
```

## Directives

| Directive | Grammar | Example |
|-----------|---------|---------|
| `@cert <path>` | one arg — PKCS#12 or PEM file (combined), or (with `_key`) cert file | `@cert ./client.pfx` |
| `@cert-pass <variable-or-literal>` | optional one arg; variable-resolved; never hardcoded in code | `@cert-pass {{cert_pass}}` |

Syntax rules:
- `@cert-pass` is only meaningful with `@cert`; a `@cert-pass` without `@cert` → `InvalidAuthDirective`.
- Missing `@cert-pass` on a passphrase-protected identity → clear `ClientCertError` at `load()`.
- Path is resolved relative to the workspace root (worktree) or as given; the passphrase value travels through the Feature 4 variable resolver (FR-011) and reaches logs only as `"***"`.

## Identity loading (FR-004)

| Source | Extension | Approach |
|--------|-----------|----------|
| PKCS#12 | `.pfx` / `.p12` | `pkcs12` crate: parse/decrypt `SafeBag` with resolved passphrase → cert chain + private key |
| PEM paired | `.crt` / `.pem` + `.key` | `pem` crate: parse blocks, match pair; key may be `RSA PRIVATE KEY` or `PRIVATE KEY` |
| PEM combined | `.pem` (cert + key blocks in one file) | `pem` crate: extract both block kinds |

After load, both formats unify behind `LoadedIdentity { cert_chain, private_key, source }` so the engine seam is format-agnostic.

## Mapping Rules

| Failure | Error | User message shape |
|---------|-------|--------------------|
| Missing file / bad path | `ClientCertError` | `Could not load client certificate "{path}": file not found.` |
| Unparseable PKCS#12 / PEM | `ClientCertError` | `Could not load client certificate "{path}": malformed identity ({detail}).` |
| Wrong or missing passphrase | `ClientCertError` | `Could not unlock client certificate "{path}": bad passphrase or unsupported cipher ({detail}).` (never the passphrase) |
| PKCS#12 has no private key | `ClientCertError` | `PKCS#12 bundle "{path}" contains no private key.` |
| PEM key/cert mismatch | `ClientCertError` | `Private key does not match certificate in "{path}".` |
| `@cert-pass` without `@cert` | `InvalidAuthDirective` | `@cert-pass requires an @cert directive.` |

## Attach seam (dormant capability)

The `NativeHttpRequest` (src/http/client.rs) reserves a `ClientIdentity` attach point. When a future `zed_extension_api` exposes TLS/cert configuration on `http-request`, `ClientCertAuthProvider::prepare` attaches the validated identity before the handshake and the seam activates with no change to the parser/load/validate layers. Until then the provider validates and holds the identity, and a configured-but-unattachable request still benefits from fail-fast `load()` errors and redaction.

## Out of Bounds

- Does **not** write, generate, or persist certificates or passphrases.
- Does **not** spawn `openssl` or any external tool (Native Zed Integration).
- Does **not** implement client-certificate authentication for tool-based (CLI) execution mode.
- Raw passphrases and key material never appear in logs or errors (CL-6).
