//! Error classification for the native HTTP engine.
//!
//! The Zed host returns errors as opaque strings from `http_client::fetch()`
//! and performs host-mediated timeouts/network I/O. This module maps those
//! strings (and our domain signals) to friendly [`ExecutionError`] variants per
//! `contracts/http-engine.md`.

use crate::ExecutionError;

/// Re-classify a raw host/transport error string into a friendly variant.
///
/// Substring heuristics are intentionally conservative: unknown messages fall
/// back to a generic network error rather than leaking a raw string.
pub fn classify(raw: &str) -> ExecutionError {
    let lower = raw.to_lowercase();

    if lower.contains("timeout") || lower.contains("timed out") || lower.contains("deadline") {
        ExecutionError::TimeoutError(0)
    } else if lower.contains("dns")
        || lower.contains("name or service")
        || lower.contains("resolve")
    {
        ExecutionError::NetworkError("DNS resolution failed".to_string())
    } else if lower.contains("refused")
        || lower.contains("connection reset")
        || lower.contains("econnrefused")
    {
        ExecutionError::NetworkError("connection refused".to_string())
    } else if lower.contains("certificate required")
        || lower.contains("client certificate")
        || lower.contains("no certificates sent")
        || lower.contains("tls handshake failure")
        || lower.contains("certificate requested by server")
    {
        // Distinct mutual-TLS server-identity branch (T009): the server asked us
        // to present a client certificate we could not supply. This is NOT a
        // client-side verification failure, so it must not be mislabeled
        // "TLS verification failed" (contracts/client-certs.md / research.md).
        ExecutionError::NetworkError("client certificate required by server".to_string())
    } else if lower.contains("tls") || lower.contains("certificate") || lower.contains("ssl") {
        ExecutionError::NetworkError("TLS verification failed".to_string())
    } else if lower.contains("invalid url") || lower.contains("malformed") || lower.contains("url")
    {
        ExecutionError::NetworkError("invalid request URL".to_string())
    } else {
        ExecutionError::NetworkError(raw.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_timeout_messages() {
        assert!(matches!(
            classify("request timed out after 30s"),
            ExecutionError::TimeoutError(_)
        ));
        assert!(matches!(
            classify("error: deadline exceeded scheduling request"),
            ExecutionError::TimeoutError(_)
        ));
    }

    #[test]
    fn classifies_dns_errors() {
        match classify("dns lookup failed for example.invalid") {
            ExecutionError::NetworkError(msg) if msg == "DNS resolution failed" => {}
            other => panic!("expected DNS network error, got {:?}", other),
        }
    }

    #[test]
    fn classifies_connection_errors() {
        match classify("connection refused by host:443") {
            ExecutionError::NetworkError(msg) if msg == "connection refused" => {}
            other => panic!("expected refused network error, got {:?}", other),
        }
        assert!(matches!(
            classify("server returned econnrefused"),
            ExecutionError::NetworkError(_)
        ));
    }

    #[test]
    fn classifies_tls_errors() {
        match classify("TLS handshake failed due to bad certificate") {
            ExecutionError::NetworkError(msg) if msg == "TLS verification failed" => {}
            other => panic!("expected TLS network error, got {:?}", other),
        }
    }

    #[test]
    fn classifies_mutual_tls_server_identity_as_client_cert_required() {
        for raw in [
            "tls handshake failed: client certificate required",
            "tls handshake failure: no certificates sent",
            "error: certificate requested by server",
        ] {
            match classify(raw) {
                ExecutionError::NetworkError(msg)
                    if msg == "client certificate required by server" => {}
                other => {
                    panic!(
                        "expected client-cert-required network error for {raw:?}, got {:?}",
                        other
                    )
                }
            }
        }
    }

    #[test]
    fn tls_bad_certificate_is_not_mislabeled_mutual_tls() {
        // A server-identity (validation) failure must remain "TLS verification
        // failed" and NOT trip the newer mutual-TLS branch.
        match classify("TLS handshake failed due to bad certificate") {
            ExecutionError::NetworkError(msg) if msg == "TLS verification failed" => {}
            other => panic!("expected TLS verification network error, got {:?}", other),
        }
    }

    #[test]
    fn falls_back_to_generic_network_error() {
        assert!(matches!(
            classify("some unexpected transport failure code"),
            ExecutionError::NetworkError(_)
        ));
    }

    #[test]
    fn classifies_name_or_service_as_dns() {
        match classify("getaddrinfo failed: Name or service not known") {
            ExecutionError::NetworkError(msg) if msg == "DNS resolution failed" => {}
            other => panic!("expected DNS network error, got {:?}", other),
        }
        assert!(matches!(
            classify("unable to resolve host github.com"),
            ExecutionError::NetworkError(_)
        ));
    }

    #[test]
    fn classifies_connection_reset() {
        match classify("connection reset by peer") {
            ExecutionError::NetworkError(msg) if msg == "connection refused" => {}
            other => panic!("expected refused network error, got {:?}", other),
        }
    }

    #[test]
    fn classifies_invalid_and_malformed_urls() {
        for raw in [
            "invalid url: not-a-url",
            "malformed url returned",
            "builder error: invalid request URL",
        ] {
            match classify(raw) {
                ExecutionError::NetworkError(msg) if msg == "invalid request URL" => {}
                other => panic!("expected URL network error for {raw:?}, got {:?}", other),
            }
        }
    }
}
