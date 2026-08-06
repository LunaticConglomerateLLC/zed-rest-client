//! Parsed advanced-authentication directive configuration (Feature 005).
//!
//! [`HttpRequest`] carries at most one [`AuthConfig`] (the last `@`-auth
//! directive in the block wins). Values may hold `{{variable}}` references —
//! the Feature 4 resolver resolves them before the provider is constructed
//! (FR-011). The executor builds the concrete provider from the resolved
//! config right before dispatch.

/// Configuration captured from advanced auth directives.
///
/// `Digest` credentials follow the Feature 004 convention: the directive is
/// zero-argument and reads the conventional `username` / `password` variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthConfig {
    /// `@auth digest` — RFC 7616. Credentials resolved from `{{username}}` /
    /// `{{password}}` at execution time.
    Digest { username: String, password: String },
    /// `@cert <path>` plus optional `@cert-pass <var>` (PKCS#12 / PEM identity).
    ClientCert {
        /// Certificate identity path (`.pfx`, `.p12`, combined PEM or cert file).
        path: Option<String>,
        /// Optional passphrase, resolved from a variable.
        cert_pass: Option<String>,
    },
    /// `@aws-sign-v4 <region> <service> [profile]` — SigV4 request signing.
    AwsSigV4 {
        region: String,
        service: String,
        profile: Option<String>,
    },
    /// `@azure-ad <tenant> <client_id> <client_secret> [scope]` — Azure AD
    /// OAuth2 client-credentials token.
    AzureAd {
        tenant: String,
        client_id: String,
        client_secret: String,
        scope: Option<String>,
    },
}
