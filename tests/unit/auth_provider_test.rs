//! Contract tests for the [`AuthProvider`] seam and the built-in
//! Basic/Bearer adapter (Feature 005, T005).
//!
//! The [`DirectiveAuthProvider`] must wrap the Feature 4
//! `build_authorization_header`/`AuthDirective` logic so the behaviour is
//! byte-identical with `tests/unit/variables_auth_test.rs` while exposing the
//! unified [`AuthProvider::prepare`] entry point.

use zed_extension_api::http_client::HttpMethod as ZedMethod;
use zed_rest_client::auth::{AuthPreparation, AuthProvider, DirectiveAuthProvider};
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
