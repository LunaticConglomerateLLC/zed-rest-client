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
