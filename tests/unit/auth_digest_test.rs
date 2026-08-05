//! Unit tests for RFC 7616 Digest authentication (Feature 005, US1 / T010/T011).
//!
//! TDD: these tests target `zed_rest_client::auth::digest` and are written
//! before the module exists (observed compile-fail = red), then the module is
//! implemented until the known-answer matches the RFC-printed value.

use zed_rest_client::auth::digest::DigestAuthProvider;
use zed_rest_client::ExecutionError;

const VECTOR_USERNAME: &str = "Mufasa";
const VECTOR_REALM: &str = "testrealm@host.com";
const VECTOR_PASSWORD: &str = "Circle Of Life";
const VECTOR_NONCE: &str = "dcd98b7102dd2f0e8b11d0f600bfb0c093";
const VECTOR_CNONCE: &str = "0a4f113b";
const VECTOR_RESPONSE: &str = "6629fae49393a05397450978507c4ef1";
const VECTOR_OPAQUE: &str = "5ccc069c403ebaf9f0171e9517f40e41";

fn vector_challenge(additional: &str) -> String {
    format!(
        "Digest realm=\"{VECTOR_REALM}\", qop=\"auth\", nonce=\"{VECTOR_NONCE}\", opaque=\"{VECTOR_OPAQUE}\"{additional}"
    )
}

/// RFC 7616 §3.5 stands as the byte-for-byte known-answer vector.
fn expected_vector_value() -> String {
    format!(
        "username=\"{VECTOR_USERNAME}\", realm=\"{VECTOR_REALM}\", nonce=\"{VECTOR_NONCE}\", \
         uri=\"/dir/index.html\", qop=auth, algorithm=MD5, response=\"{VECTOR_RESPONSE}\", \
         nc=00000001, cnonce=\"{VECTOR_CNONCE}\", opaque=\"{VECTOR_OPAQUE}\""
    )
}

/// Parse returned header fields (`key="value"` or `key=value`) into a map.
fn fields(value: &str) -> std::collections::HashMap<String, String> {
    value
        .split(',')
        .map(|part| {
            let (k, v) = part.trim().split_once('=').unwrap_or((part.trim(), ""));
            (k.to_string(), v.trim_matches('"').to_string())
        })
        .collect()
}

#[test]
fn known_answer_matches_rfc_7616_example() {
    let mut provider = DigestAuthProvider::new(VECTOR_USERNAME.into(), VECTOR_PASSWORD.into());
    let value = provider
        .handle_challenge_with_cnonce(
            &vector_challenge(""),
            "GET",
            "/dir/index.html",
            VECTOR_CNONCE,
        )
        .unwrap();

    assert_eq!(value, expected_vector_value());
}

#[test]
fn qop_auth_response_matches_rfc_quadruple() {
    let mut provider = DigestAuthProvider::new(VECTOR_USERNAME.into(), VECTOR_PASSWORD.into());
    let value = provider
        .handle_challenge_with_cnonce(
            &vector_challenge(""),
            "GET",
            "/dir/index.html",
            VECTOR_CNONCE,
        )
        .unwrap();
    let f = fields(&value);
    assert_eq!(f.get("response").map(|s| s.as_str()), Some(VECTOR_RESPONSE));
}

#[test]
fn nc_increments_monotonically_on_same_nonce() {
    let mut provider = DigestAuthProvider::new(VECTOR_USERNAME.into(), VECTOR_PASSWORD.into());
    let first = provider
        .handle_challenge_with_cnonce(
            &vector_challenge(""),
            "GET",
            "/dir/index.html",
            VECTOR_CNONCE,
        )
        .unwrap();
    let second = provider
        .handle_challenge_with_cnonce(&vector_challenge(""), "GET", "/dir/index.html", "0a4f113c")
        .unwrap();

    assert_eq!(
        fields(&first).get("nc").map(|s| s.as_str()),
        Some("00000001")
    );
    assert_eq!(
        fields(&second).get("nc").map(|s| s.as_str()),
        Some("00000002")
    );
}

#[test]
fn new_nonce_resets_nc_counter() {
    let mut provider = DigestAuthProvider::new(VECTOR_USERNAME.into(), VECTOR_PASSWORD.into());
    let first = provider
        .handle_challenge_with_cnonce(&vector_challenge(""), "GET", "/dir/index.html", "0a4f113b")
        .unwrap();
    let second = provider
        .handle_challenge_with_cnonce(&vector_challenge(""), "GET", "/dir/index.html", "0a4f113c")
        .unwrap();
    let third = provider
        .handle_challenge_with_cnonce(
            "Digest realm=\"other@host.com\", qop=\"auth\", nonce=\"dcd98b7102dd2f0e8b11d0f600bfb0f0f\"",
            "GET",
            "/other.html",
            "0a4f113d",
        )
        .unwrap();

    assert_eq!(
        fields(&first).get("nc").map(|s| s.as_str()),
        Some("00000001")
    );
    assert_eq!(
        fields(&second).get("nc").map(|s| s.as_str()),
        Some("00000002")
    );
    assert_eq!(
        fields(&third).get("nc").map(|s| s.as_str()),
        Some("00000001")
    );
}

#[test]
fn cnonce_is_fresh_hex_per_challenge() {
    let mut provider = DigestAuthProvider::new(VECTOR_USERNAME.into(), VECTOR_PASSWORD.into());
    let first = provider
        .handle_challenge(&vector_challenge(""), "GET", "/dir/index.html")
        .unwrap();
    let second = provider
        .handle_challenge(&vector_challenge(""), "GET", "/dir/index.html")
        .unwrap();

    let c1 = fields(&first).get("cnonce").cloned().unwrap_or_default();
    let c2 = fields(&second).get("cnonce").cloned().unwrap_or_default();
    assert_ne!(c1, c2, "cnonce must be fresh per challenge");
    for c in [&c1, &c2] {
        assert_eq!(c.len(), 16, "cnonce must be 16 hex chars");
        assert!(
            c.chars().all(|ch| ch.is_ascii_hexdigit()),
            "cnonce must be hex"
        );
    }
}

#[test]
fn unsupported_algorithm_errors() {
    let mut provider = DigestAuthProvider::new(VECTOR_USERNAME.into(), VECTOR_PASSWORD.into());
    let result = provider.handle_challenge(
        &vector_challenge(", algorithm=MD5-sess"),
        "GET",
        "/dir/index.html",
    );
    match result {
        Err(ExecutionError::UnsupportedDigestChallenge(reason)) => {
            assert!(reason.contains("MD5-sess"), "unexpected reason: {reason}")
        }
        other => panic!("expected UnsupportedDigestChallenge, got {:?}", other),
    }
}

#[test]
fn qop_auth_int_only_is_unsupported() {
    let mut provider = DigestAuthProvider::new(VECTOR_USERNAME.into(), VECTOR_PASSWORD.into());
    let result = provider.handle_challenge(
        "Digest realm=\"t\", qop=\"auth-int\", nonce=\"abc\"",
        "GET",
        "/",
    );
    match result {
        Err(ExecutionError::UnsupportedDigestChallenge(reason)) => {
            assert!(reason.contains("auth-int"), "unexpected reason: {reason}")
        }
        other => panic!("expected UnsupportedDigestChallenge, got {:?}", other),
    }
}

#[test]
fn qop_list_containing_auth_is_honored() {
    let mut provider = DigestAuthProvider::new(VECTOR_USERNAME.into(), VECTOR_PASSWORD.into());
    let value = provider
        .handle_challenge(
            "Digest realm=\"t\", qop=\"auth,auth-int\", nonce=\"abc\"",
            "GET",
            "/",
        )
        .unwrap();
    let f = fields(&value);
    assert_eq!(f.get("qop").map(|s| s.as_str()), Some("auth"));
    assert!(f.contains_key("response"));
}

#[test]
fn qop_omitted_uses_qop_less_digest() {
    let mut provider = DigestAuthProvider::new(VECTOR_USERNAME.into(), VECTOR_PASSWORD.into());
    let value = provider
        .handle_challenge_with_cnonce(
            "Digest realm=\"t\", nonce=\"abc\"",
            "GET",
            "/",
            VECTOR_CNONCE,
        )
        .unwrap();
    let f = fields(&value);
    assert!(!f.contains_key("qop"), "no qop expected: {value}");
    assert!(!f.contains_key("nc"), "no nc expected when qop omitted");
    assert!(
        !f.contains_key("cnonce"),
        "no cnonce expected when qop omitted"
    );
    assert!(f.contains_key("response"));
}

#[test]
fn missing_realm_is_malformed() {
    let mut provider = DigestAuthProvider::new(VECTOR_USERNAME.into(), VECTOR_PASSWORD.into());
    let result = provider.handle_challenge("Digest qop=\"auth\", nonce=\"abc\"", "GET", "/");
    match result {
        Err(ExecutionError::DigestAuthFailed(reason)) => {
            assert!(
                reason.contains("Invalid digest challenge from server"),
                "unexpected reason: {reason}"
            )
        }
        other => panic!("expected DigestAuthFailed, got {:?}", other),
    }
}

#[test]
fn missing_nonce_is_malformed() {
    let mut provider = DigestAuthProvider::new(VECTOR_USERNAME.into(), VECTOR_PASSWORD.into());
    let result = provider.handle_challenge("Digest realm=\"t\", qop=\"auth\"", "GET", "/");
    match result {
        Err(ExecutionError::DigestAuthFailed(reason)) => {
            assert!(
                reason.contains("Invalid digest challenge from server"),
                "unexpected reason: {reason}"
            )
        }
        other => panic!("expected DigestAuthFailed, got {:?}", other),
    }
}

#[test]
fn opaque_is_echoed_when_present() {
    let mut provider = DigestAuthProvider::new(VECTOR_USERNAME.into(), VECTOR_PASSWORD.into());
    let value = provider
        .handle_challenge_with_cnonce(
            &vector_challenge(""),
            "GET",
            "/dir/index.html",
            VECTOR_CNONCE,
        )
        .unwrap();
    let f = fields(&value);
    assert_eq!(f.get("opaque").map(|s| s.as_str()), Some(VECTOR_OPAQUE));
}

#[test]
fn algorithm_defaults_to_md5_without_qop_header() {
    let mut provider = DigestAuthProvider::new(VECTOR_USERNAME.into(), VECTOR_PASSWORD.into());
    let value = provider
        .handle_challenge_with_cnonce("Digest realm=\"t\", nonce=\"abc\"", "GET", "/", "0a4f113b")
        .unwrap();
    assert!(
        value.contains("algorithm=MD5"),
        "missing algorithm: {value}"
    );
}
