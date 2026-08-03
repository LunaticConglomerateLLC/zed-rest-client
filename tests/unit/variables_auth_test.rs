//! Unit tests for auth directive header construction (T025/T034 cross-check).
//!
//! Inline unit tests already live with the implementation; this file adds
//! integration-style checks through the public API.

extern crate zed_rest_client;

use zed_rest_client::variables::auth::{base64_encode, build_authorization_header, AuthDirective};
use zed_rest_client::ExecutionError;

#[test]
fn test_base64_padding_reference_vectors() {
    assert_eq!(base64_encode(b""), "");
    assert_eq!(base64_encode(b"f"), "Zg==");
    assert_eq!(base64_encode(b"fo"), "Zm8=");
    assert_eq!(base64_encode(b"foo"), "Zm9v");
    assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
    assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
    assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
}

#[test]
fn test_basic_header_from_plain_literals() {
    let header = build_authorization_header(
        &AuthDirective::Basic {
            username: "user".to_string(),
            password: "pass".to_string(),
        },
        |v| Some(v.to_string()),
    )
    .unwrap();
    assert_eq!(
        header,
        Some((
            "Authorization".to_string(),
            "Basic dXNlcjpwYXNz".to_string()
        ))
    );
}

#[test]
fn test_bearer_does_not_encode() {
    let header = build_authorization_header(
        &AuthDirective::Bearer {
            token: "s3cr3t".to_string(),
        },
        |v| Some(v.to_string()),
    )
    .unwrap();
    assert_eq!(
        header,
        Some(("Authorization".to_string(), "Bearer s3cr3t".to_string()))
    );
}

#[test]
fn test_none_yields_no_header() {
    assert_eq!(
        build_authorization_header(&AuthDirective::None, |_| None).unwrap(),
        None
    );
}

#[test]
fn test_undefined_credential_is_undef_var_error() {
    let err = build_authorization_header(
        &AuthDirective::Basic {
            username: "{{user}}".to_string(),
            password: "x".to_string(),
        },
        |_| None,
    )
    .unwrap_err();
    assert!(matches!(err, ExecutionError::UndefinedVariable(_)));
}

#[test]
fn test_non_ascii_basic_password_is_invalid_directive() {
    let err = build_authorization_header(
        &AuthDirective::Basic {
            username: "a".to_string(),
            password: "säcret".to_string(),
        },
        |v| Some(v.to_string()),
    )
    .unwrap_err();
    assert!(matches!(err, ExecutionError::InvalidAuthDirective(_)));
}
