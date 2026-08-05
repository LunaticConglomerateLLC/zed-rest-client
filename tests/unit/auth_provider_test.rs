//! Contract tests for the [`AuthProvider`] seam and the built-in
//! Basic/Bearer adapter (Feature 005, T005).
//!
//! The [`DirectiveAuthProvider`] must wrap the Feature 4
//! `build_authorization_header`/`AuthDirective` logic so the behaviour is
//! byte-identical with `tests/unit/variables_auth_test.rs` while exposing the
//! unified [`AuthProvider::prepare`] entry point.

use zed_extension_api::http_client::HttpMethod as ZedMethod;
use zed_rest_client::auth::{
    AuthPreparation, AuthProvider, CredentialRedactor, DirectiveAuthProvider,
};
use zed_rest_client::http::error::classify;
use zed_rest_client::variables::auth::AuthDirective;
use zed_rest_client::NativeHttpRequest;

fn native() -> NativeHttpRequest {
    NativeHttpRequest {
        method: ZedMethod::Get,
        url: "https://example.com".to_string(),
        headers: Vec::new(),
        body: None,
        follow_redirects: true,
        tls_client_identity: None,
    }
}

fn authorization_values(request: &NativeHttpRequest) -> Vec<String> {
    request
        .headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("authorization"))
        .map(|(_, value)| value.clone())
        .collect()
}

#[test]
fn basic_prepares_single_authorization_header() {
    let mut request = native();
    let provider = DirectiveAuthProvider::from_directive(AuthDirective::Basic {
        username: "admin".into(),
        password: "s3cret".into(),
    });

    let prep = provider.prepare(&mut request).unwrap();

    assert_eq!(prep, AuthPreparation::Ready);
    assert_eq!(
        authorization_values(&request),
        vec!["Basic YWRtaW46czNjcmV0".to_string()]
    );
}

#[test]
fn bearer_prepares_single_authorization_header() {
    let mut request = native();
    let provider = DirectiveAuthProvider::from_directive(AuthDirective::Bearer {
        token: "s3cret-token".into(),
    });

    let prep = provider.prepare(&mut request).unwrap();

    assert_eq!(prep, AuthPreparation::Ready);
    assert_eq!(
        authorization_values(&request),
        vec!["Bearer s3cret-token".to_string()]
    );
}

#[test]
fn none_leaves_headers_untouched() {
    let mut request = native();
    request
        .headers
        .push(("content-type".to_string(), "application/json".to_string()));
    let provider = DirectiveAuthProvider::from_directive(AuthDirective::None);

    let prep = provider.prepare(&mut request).unwrap();

    assert_eq!(prep, AuthPreparation::Ready);
    assert_eq!(request.headers.len(), 1);
    assert!(authorization_values(&request).is_empty());
}

#[test]
fn basic_overwrites_case_insensitive_existing_authorization() {
    let mut request = native();
    request.headers.push((
        "Authorization".to_string(),
        "Bearer stale-token".to_string(),
    ));
    let provider = DirectiveAuthProvider::from_directive(AuthDirective::Basic {
        username: "admin".into(),
        password: "s3cret".into(),
    });

    provider.prepare(&mut request).unwrap();

    assert_eq!(
        authorization_values(&request),
        vec!["Basic YWRtaW46czNjcmV0".to_string()]
    );
}

#[test]
fn scheme_name_reports_directive_kind() {
    let cases = [
        (
            AuthDirective::Basic {
                username: "u".into(),
                password: "p".into(),
            },
            "basic",
        ),
        (AuthDirective::Bearer { token: "t".into() }, "bearer"),
        (AuthDirective::None, "none"),
    ];

    for (directive, expected) in cases {
        let provider = DirectiveAuthProvider::from_directive(directive);
        assert_eq!(provider.scheme_name(), expected);
    }
}

/// Raw credentials that must never surface in redacted output (SC-006).
const SECRETS: &[&str] = &[
    "Basic YWRtaW46czNjcmV0",
    "Bearer s3cret-token",
    "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY",
    "AKIDEXAMPLE",
    "sup3r-s3cret-cl13nt",
];

#[test]
fn cross_scheme_redaction_hides_all_raw_credentials() {
    let redactor = CredentialRedactor;

    // Simulated emissions that carry raw credential material for every scheme.
    let emissions = [
        // digest response hex + header material
        "Authorization: Digest username=\"Mufasa\", response=\"6629fae49393a05397450978507c4ef1\"",
        // client-cert passphrase path
        "passphrase=sup3r-s3cret-cl13nt for client.pfx",
        // sigv4 Authorization + secret-key material
        "x-amz-security-token=wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY",
        "Authorization: AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20130524/us-east-1/s3/aws4_request, SignedHeaders=host, Signature=14f6a0997b2b70a86f4726658a6575b5109092ccb5fd328f51b369c44b4ac958",
        // azure token fetch error carrying request form
        "grant_type=client_credentials client_secret=sup3r-s3cret-cl13nt",
        // generic Basic/Bearer
        "Authorization: Basic YWRtaW46czNjcmV0",
    ];

    for emission in emissions {
        let redacted = redactor.redact_text(emission);
        for secret in SECRETS {
            assert!(
                !redacted.contains(secret),
                "raw credential leaked through redaction for `{emission}` => `{redacted}`"
            );
        }
    }
}

#[test]
fn sensitive_headers_are_fully_masked_under_redaction() {
    let redactor = CredentialRedactor;
    for (name, value) in [
        ("Authorization", "Basic YWRtaW46czNjcmV0"),
        ("Proxy-Authorization", "Bearer s3cret-token"),
        (
            "X-Amz-Security-Token",
            "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY",
        ),
        (
            "X-Amz-Credential",
            "AKIDEXAMPLE/20130524/us-east-1/s3/aws4_request",
        ),
        (
            "X-Amz-Signature",
            "14f6a0997b2b70a86f4726658a6575b5109092ccb5fd328f51b369c44b4ac958",
        ),
        ("x-api-key", "k_v3ry-s3cr3t"),
        ("x-custom-client-secret", "sup3r-s3cret-cl13nt"),
        ("x-custom-auth-token", "tok-v3ry-s3cr3t"),
    ] {
        assert_eq!(
            redactor.redact_header(name, value),
            "***",
            "header `{name}` was not fully redacted"
        );
    }
}

#[test]
fn classified_errors_pass_through_redaction_without_credentials() {
    let redactor = CredentialRedactor;
    // Network/TLS classification text never carries credentials.
    let raw = classify("connection refused");
    let display = format!("{raw}");
    let redacted = redactor.redact_text(&display);
    assert_eq!(redacted, display);
    for secret in SECRETS {
        assert!(!redacted.contains(secret));
    }
}
