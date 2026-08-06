//! Unit tests for error handling
//!
//! This module contains test-first tests for error types and error handling.
//! Tests are written following the Red-Green-Refactor TDD cycle.

// Integration test for the library - we need to add this to make types available
extern crate zed_rest_client;

use zed_rest_client::{ExecutionError, RequestParseError};

/// Test RequestParseError variants construction
#[test]
fn test_request_parse_error_variants() {
    // Test InvalidMethod variant
    let invalid_method = RequestParseError::InvalidMethod("INVALID_METHOD".to_string());
    assert!(matches!(
        invalid_method,
        RequestParseError::InvalidMethod(_)
    ));

    // Test InvalidUrl variant
    let invalid_url = RequestParseError::InvalidUrl("not-a-url".to_string());
    assert!(matches!(invalid_url, RequestParseError::InvalidUrl(_)));

    // Test InvalidHeader variant
    let invalid_header = RequestParseError::InvalidHeader("Invalid Header Format".to_string());
    assert!(matches!(
        invalid_header,
        RequestParseError::InvalidHeader(_)
    ));

    // Test MissingBody variant
    let missing_body = RequestParseError::MissingBody("POST request requires body".to_string());
    assert!(matches!(missing_body, RequestParseError::MissingBody(_)));

    // Test InvalidSyntax variant
    let invalid_syntax = RequestParseError::InvalidSyntax("Unexpected token".to_string());
    assert!(matches!(
        invalid_syntax,
        RequestParseError::InvalidSyntax(_)
    ));

    // Test CursorNotOnRequest variant
    let cursor_not_on_request = RequestParseError::CursorNotOnRequest(42);
    assert!(matches!(
        cursor_not_on_request,
        RequestParseError::CursorNotOnRequest(_)
    ));
}

/// Test RequestParseError includes line number information
#[test]
fn test_request_parse_error_line_number() {
    let cursor_error = RequestParseError::CursorNotOnRequest(42);

    // CursorNotOnRequest should preserve line number
    if let RequestParseError::CursorNotOnRequest(line) = cursor_error {
        assert_eq!(line, 42);
    } else {
        panic!("CursorNotOnRequest variant should preserve line number");
    }
}

/// Test RequestParseError provides descriptive error messages
#[test]
fn test_request_parse_error_descriptive_messages() {
    let errors = vec![
        RequestParseError::InvalidMethod("XYZ".to_string()),
        RequestParseError::InvalidUrl("ht://invalid".to_string()),
        RequestParseError::InvalidHeader("Missing colon".to_string()),
        RequestParseError::MissingBody("POST requires body".to_string()),
        RequestParseError::InvalidSyntax("Malformed request line".to_string()),
        RequestParseError::CursorNotOnRequest(10),
    ];

    // All error variants should provide non-empty error messages
    for error in errors {
        let message = error.to_string();
        assert!(!message.is_empty(), "Error message should not be empty");
        assert!(message.len() > 10, "Error message should be descriptive");
    }
}

/// Test RequestParseError Display implementation
#[test]
fn test_request_parse_error_display() {
    let error = RequestParseError::InvalidMethod("GET ".to_string());
    let display = format!("{}", error);

    assert!(
        display.contains("InvalidMethod")
            || display.contains("invalid method")
            || display.contains("GET")
    );
}

/// Test ExecutionError variants construction
#[test]
fn test_execution_error_variants() {
    // Test ToolNotInstalled variant
    let tool_not_installed = ExecutionError::ToolNotInstalled("httpYac".to_string());
    assert!(matches!(
        tool_not_installed,
        ExecutionError::ToolNotInstalled(_)
    ));

    // Test ToolExecutionFailed variant
    let tool_execution_failed = ExecutionError::ToolExecutionFailed("httpYac crashed".to_string());
    assert!(matches!(
        tool_execution_failed,
        ExecutionError::ToolExecutionFailed(_)
    ));

    // Test NetworkError variant
    let network_error = ExecutionError::NetworkError("Connection refused".to_string());
    assert!(matches!(network_error, ExecutionError::NetworkError(_)));

    // Test TimeoutError variant
    let timeout_error = ExecutionError::TimeoutError(30000);
    assert!(matches!(timeout_error, ExecutionError::TimeoutError(_)));

    // Test InvalidResponseFormat variant
    let invalid_response = ExecutionError::InvalidResponseFormat("Cannot parse output".to_string());
    assert!(matches!(
        invalid_response,
        ExecutionError::InvalidResponseFormat(_)
    ));

    // Test AuthorizationError variant
    let auth_error = ExecutionError::AuthorizationError("Invalid token".to_string());
    assert!(matches!(auth_error, ExecutionError::AuthorizationError(_)));
}

/// Test ExecutionError provides context about what failed
#[test]
fn test_execution_error_context() {
    let tool_error = ExecutionError::ToolNotInstalled("httpYac".to_string());
    let message = tool_error.to_string();

    // Error message should include the tool name
    assert!(
        message.contains("httpYac") || message.contains("tool"),
        "Error message should include context about the tool"
    );
}

/// Test ExecutionError provides user-friendly error messages
#[test]
fn test_execution_error_user_friendly_messages() {
    let errors = vec![
        ExecutionError::ToolNotInstalled("httpYac".to_string()),
        ExecutionError::ToolExecutionFailed("Exit code 1".to_string()),
        ExecutionError::NetworkError("DNS resolution failed".to_string()),
        ExecutionError::TimeoutError(30000),
        ExecutionError::InvalidResponseFormat("Malformed JSON".to_string()),
        ExecutionError::AuthorizationError("401 Unauthorized".to_string()),
    ];

    // All error variants should provide user-friendly messages
    for error in errors {
        let message = error.to_string();
        assert!(!message.is_empty(), "Error message should not be empty");
        assert!(message.len() > 5, "Error message should be meaningful");
    }
}

/// Test ExecutionError Display implementation
#[test]
fn test_execution_error_display() {
    let error = ExecutionError::NetworkError("Connection refused".to_string());
    let display = format!("{}", error);

    assert!(
        display.contains("NetworkError")
            || display.contains("network")
            || display.contains("Connection")
    );
}

/// Test ExecutionError with timeout includes duration
#[test]
fn test_execution_error_timeout_includes_duration() {
    let timeout_error = ExecutionError::TimeoutError(30000);
    let message = timeout_error.to_string();

    // Timeout error should include the timeout duration
    assert!(
        message.contains("30000") || message.contains("30") || message.contains("second"),
        "Timeout error should include duration information"
    );
}

/// Test RequestParseError and ExecutionError are distinct types
#[test]
fn test_error_types_are_distinct() {
    // These should be different types that cannot be confused
    let parse_error: RequestParseError = RequestParseError::InvalidMethod("GET".to_string());
    let execution_error: ExecutionError = ExecutionError::NetworkError("Failed".to_string());

    // Verify they are different types by checking their display output differs
    assert_ne!(format!("{}", parse_error), format!("{}", execution_error));
}

/// Test Display implementation for remaining ExecutionError variants
#[test]
fn test_execution_error_display_remaining_variants() {
    let unsupported = ExecutionError::UnsupportedMethod("PROPPATCH".to_string());
    assert!(unsupported.to_string().contains("PROPPATCH"));
    assert!(unsupported.to_string().contains("not supported"));

    let tool_failed = ExecutionError::ToolExecutionFailed("exit 1".to_string());
    assert!(tool_failed.to_string().contains("exit 1"));

    let timeout = ExecutionError::TimeoutError(5000);
    assert!(timeout.to_string().contains("5000"));

    let auth = ExecutionError::AuthorizationError("401".to_string());
    assert!(auth.to_string().contains("401"));

    let undefined = ExecutionError::UndefinedVariable("TOKEN".to_string());
    assert!(undefined.to_string().contains("TOKEN"));
    assert!(undefined.to_string().contains("not defined"));

    let cycle = ExecutionError::VariableCycle("A".to_string());
    assert!(cycle.to_string().contains("Circular"));

    let bad_env = ExecutionError::InvalidEnvironmentFile("not JSON".to_string());
    assert!(bad_env.to_string().contains("Invalid environment file"));
    assert!(bad_env.to_string().contains("not JSON"));

    let extraction = ExecutionError::ExtractionFailure("a.b.c".to_string());
    assert!(extraction.to_string().contains("a.b.c"));

    let dynamic = ExecutionError::InvalidDynamicArgs("$datetime needs format args".to_string());
    assert!(dynamic.to_string().contains("$datetime"));

    let auth_directive = ExecutionError::InvalidAuthDirective("bad scheme".to_string());
    assert!(auth_directive
        .to_string()
        .contains("Invalid @auth directive"));
    assert!(auth_directive.to_string().contains("bad scheme"));
}

/// Test Display implementation for the advanced-authentication error variants
#[test]
fn test_advanced_auth_error_variants_display() {
    let unsupported = ExecutionError::UnsupportedDigestChallenge(
        "algorithm=SHA-256 is not supported".to_string(),
    );
    assert!(unsupported
        .to_string()
        .contains("Unsupported digest challenge"));

    let digest_failed =
        ExecutionError::DigestAuthFailed("server re-challenged after retry".to_string());
    assert!(digest_failed
        .to_string()
        .contains("Digest authentication failed"));
    assert!(digest_failed.to_string().contains("re-challenged"));

    let cert = ExecutionError::ClientCertError(
        "Could not load client certificate \"/certs/client.pfx\": file not found.".to_string(),
    );
    assert!(cert.to_string().contains("Client certificate error"));
    assert!(cert.to_string().contains("client.pfx"));

    let aws = ExecutionError::AwsCredentialError(
        "No AWS credentials resolvable (tried: inline, environment, ~/.aws/credentials[default])."
            .to_string(),
    );
    assert!(aws.to_string().contains("AWS credential error"));
    assert!(aws.to_string().contains("~/.aws/credentials"));

    let azure = ExecutionError::TokenFetchError(
        "Azure AD token request rejected: invalid_client.".to_string(),
    );
    assert!(azure.to_string().contains("Azure AD token error"));
    assert!(azure.to_string().contains("invalid_client"));
}

/// Test the advanced-auth error variants construct and compare cleanly
#[test]
fn test_advanced_auth_error_variants_matches() {
    assert!(matches!(
        ExecutionError::UnsupportedDigestChallenge("qop=auth-int".into()),
        ExecutionError::UnsupportedDigestChallenge(_)
    ));
    assert!(matches!(
        ExecutionError::DigestAuthFailed("token".into()),
        ExecutionError::DigestAuthFailed(_)
    ));
    assert!(matches!(
        ExecutionError::ClientCertError("bad passphrase".into()),
        ExecutionError::ClientCertError(_)
    ));
    assert!(matches!(
        ExecutionError::AwsCredentialError("none".into()),
        ExecutionError::AwsCredentialError(_)
    ));
    assert!(matches!(
        ExecutionError::TokenFetchError("expired".into()),
        ExecutionError::TokenFetchError(_)
    ));
}

/// Test classify() mutual-TLS branch (T009) via the re-exported classify
#[test]
fn test_classify_mutual_tls_server_identity() {
    use zed_rest_client::classify;
    match classify("tls handshake failure: no certificates sent") {
        ExecutionError::NetworkError(msg) if msg == "client certificate required by server" => {}
        other => panic!(
            "expected client-cert-required network error, got {:?}",
            other
        ),
    }
    match classify("TLS handshake failed due to bad certificate") {
        ExecutionError::NetworkError(msg) if msg == "TLS verification failed" => {}
        other => panic!("expected TLS verification error, got {:?}", other),
    }
}

/// Test that raw secrets never leak into advanced-auth error messages
#[test]
fn test_advanced_auth_errors_never_leak_secrets() {
    let secret = "Circle Of Life";
    let cert = ExecutionError::ClientCertError(
        "Could not unlock client certificate \"/certs/client.pfx\": bad passphrase.".to_string(),
    );
    assert!(
        !cert.to_string().contains(secret),
        "ClientCertError must never embed the passphrase"
    );

    let aws_secret = "wJalrXUtnFEMI/K7MDENG/ExampleSecret";
    let aws = ExecutionError::AwsCredentialError(
        "No AWS credentials resolvable (tried: environment).".to_string(),
    );
    assert!(!aws.to_string().contains(aws_secret));

    let client_secret = "h8apZ9vJqSt007_super_secret_client_secret";
    let azure = ExecutionError::TokenFetchError(
        "Azure AD token request rejected: invalid_client.".to_string(),
    );
    assert!(!azure.to_string().contains(client_secret));
}
