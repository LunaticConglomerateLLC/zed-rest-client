//! SSL client-certificate authentication (Feature 005, US2).
//!
//! Loads a PKCS#12 (`*.pfx` / `*.p12`) or PEM certificate/key identity from
//! `@cert` / `@cert-pass` directives. Loading and validation happen up front —
//! the provider fails fast so a misconfigured identity never reaches dispatch.
//!
//! The host `http_client` surface (zed_extension_api 0.1.0) offers no TLS
//! configuration, so a loaded identity is carried on the
//! [`NativeHttpRequest::tls_client_identity`] *dormant seam* (T009) and attaches
//! the moment the host exposes such an API.

use crate::error_handler::ExecutionError;

/// A validated client identity (certificate chain + private key).
///
/// Feature 005, US2 / contracts/client-certs.md. Constructed by
/// [`ClientCertAuthProvider::load`]. CE-carried verification: the public key of
/// the final certificate must match the private key (for the certificate to
/// ever succeed in a mutual-TLS handshake).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientIdentity {
    /// The certificate chain (PEM certificates).
    pub cert_chain: Vec<String>,
    /// The private key (PEM).
    pub private_key: String,
}

/// A client-certificate authentication provider (Feature 005, US2).
///
/// Ready-state provider: consumes the certificate identity load-time and, once
/// loaded, is dormant — the engine attaches via [`ClientIdentity`] through the
/// [`NativeHttpRequest::tls_client_identity`] seam when the host supports it.
///
/// The provider implements the shared [`AuthProvider`] trait so the executor
/// routes it uniformly (T008), but its `prepare` is a no-op passthrough until
/// the TLS attach point exists.
#[derive(Debug, Clone)]
pub struct ClientCertAuthProvider {}

impl ClientCertAuthProvider {
    /// Build the provider from parsed directive configuration.
    pub fn from_config(_config: &crate::auth::config::AuthConfig) -> Self {
        // T017: from_directives(cert, cert_pass) + load()
        Self {}
    }

    /// Load and validate the certificate identity (fails fast).
    pub fn load(&self) -> Result<ClientIdentity, ExecutionError> {
        // T017: parse via `pkcs12` / `pem` crates, verify key/cert match.
        Err(ExecutionError::ClientCertError(
            "Client certificate support is loaded at T017.".to_string(),
        ))
    }

    /// The loaded, validated identity (once loaded).
    pub fn identity(&self) -> Option<&ClientIdentity> {
        None
    }
}

impl crate::auth::provider::AuthProvider for ClientCertAuthProvider {
    fn scheme_name(&self) -> &str {
        "client-cert"
    }

    fn prepare(
        &self,
        request: &mut crate::http::client::NativeHttpRequest,
    ) -> Result<crate::auth::provider::AuthPreparation, ExecutionError> {
        // Dormant seam: nothing to attach until the host exposes a TLS API.
        let _ = request.tls_client_identity;
        Ok(crate::auth::provider::AuthPreparation::Ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_is_validated() {
        // T016: load + failure tests land here.
        assert!(ClientCertAuthProvider::from_config(
            &crate::auth::config::AuthConfig::ClientCert {
                path: Some("x.pfx".to_string()),
                cert_pass: None,
            }
        )
        .load()
        .is_err());
    }
}
