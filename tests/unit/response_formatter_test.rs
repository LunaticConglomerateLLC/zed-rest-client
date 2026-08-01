//! Unit tests for response formatter
//!
//! This module contains test-first tests for response formatting and output types.
//! Tests are written following the Red-Green-Refactor TDD cycle.

// Integration test for the library - we need to add this to make types available
extern crate zed_rest_client;

use std::collections::HashMap;
use zed_rest_client::{ExecutionStatus, HttpResponse, OutputType, TerminalOutput};

/// Test HttpResponse construction and validation
#[test]
fn test_http_response_construction() {
    let mut headers = HashMap::new();
    headers.insert("Content-Type".to_string(), "application/json".to_string());
    headers.insert("Content-Length".to_string(), "42".to_string());

    let response = HttpResponse::builder()
        .status_code(200)
        .status_text("OK".to_string())
        .headers(headers.clone())
        .body("{\"message\":\"success\"}".to_string())
        .execution_time_ms(150)
        .request_id("req-123".to_string())
        .build();

    assert_eq!(response.status_code, 200);
    assert_eq!(response.status_text, "OK");
    assert_eq!(response.headers, headers);
    assert_eq!(response.body, "{\"message\":\"success\"}");
    assert_eq!(response.execution_time_ms, 150);
    assert_eq!(response.request_id, "req-123");
}

/// Test HttpResponse validation - status code range
#[test]
fn test_http_response_status_code_validation() {
    // Test valid status codes
    let valid_codes = vec![100, 200, 201, 301, 400, 404, 500, 599];

    for code in valid_codes {
        let response = HttpResponse::builder()
            .status_code(code)
            .status_text("OK".to_string())
            .headers(HashMap::new())
            .body("".to_string())
            .execution_time_ms(100)
            .request_id("req-123".to_string())
            .build();

        assert!(
            response.is_valid_status_code(),
            "Status code {} should be valid",
            code
        );
    }
}

/// Test HttpResponse validation - invalid status codes
#[test]
fn test_http_response_invalid_status_code() {
    // Test invalid status codes (outside 100-599 range)
    let invalid_codes = vec![0, 99, 600, 1000];

    for code in invalid_codes {
        let response = HttpResponse::builder()
            .status_code(code)
            .status_text("Invalid".to_string())
            .headers(HashMap::new())
            .body("".to_string())
            .execution_time_ms(100)
            .request_id("req-123".to_string())
            .build();

        assert!(
            !response.is_valid_status_code(),
            "Status code {} should be invalid",
            code
        );
    }
}

/// Test HttpResponse validation - positive execution time
#[test]
fn test_http_response_execution_time_positive() {
    let response = HttpResponse::builder()
        .status_code(200)
        .status_text("OK".to_string())
        .headers(HashMap::new())
        .body("".to_string())
        .execution_time_ms(100)
        .request_id("req-123".to_string())
        .build();

    assert!(response.is_valid_execution_time());
}

/// Test HttpResponse validation - zero execution time is invalid
#[test]
fn test_http_response_zero_execution_time_invalid() {
    let response = HttpResponse::builder()
        .status_code(200)
        .status_text("OK".to_string())
        .headers(HashMap::new())
        .body("".to_string())
        .execution_time_ms(0)
        .request_id("req-123".to_string())
        .build();

    assert!(
        !response.is_valid_execution_time(),
        "Zero execution time should be invalid"
    );
}

/// Test TerminalOutput construction
#[test]
fn test_terminal_output_construction() {
    let output = TerminalOutput::new(
        "Response received successfully".to_string(),
        OutputType::Success,
    );

    assert_eq!(output.content, "Response received successfully");
    assert!(matches!(output.output_type, OutputType::Success));
}

/// Test TerminalOutput with different output types
#[test]
fn test_terminal_output_output_types() {
    let success_output = TerminalOutput::new("Success".to_string(), OutputType::Success);
    let error_output = TerminalOutput::new("Error".to_string(), OutputType::Error);
    let info_output = TerminalOutput::new("Info".to_string(), OutputType::Info);
    let warning_output = TerminalOutput::new("Warning".to_string(), OutputType::Warning);

    assert!(matches!(success_output.output_type, OutputType::Success));
    assert!(matches!(error_output.output_type, OutputType::Error));
    assert!(matches!(info_output.output_type, OutputType::Info));
    assert!(matches!(warning_output.output_type, OutputType::Warning));
}

/// Test TerminalOutput timestamp is current
#[test]
fn test_terminal_output_timestamp() {
    let before = std::time::SystemTime::now();

    let output = TerminalOutput::new("Test".to_string(), OutputType::Info);

    let after = std::time::SystemTime::now();

    // Timestamp should be between before and after (with some tolerance)
    let output_time = output.timestamp;
    let before_time = before
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let after_time = after
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;

    assert!(
        output_time >= before_time,
        "Timestamp should be after 'before' time"
    );
    assert!(
        output_time <= after_time + 1,
        "Timestamp should be before 'after' time (with tolerance)"
    );
}

/// Test TerminalOutput content formatting
#[test]
fn test_terminal_output_formatted_content() {
    let output = TerminalOutput::new("Line 1\nLine 2\nLine 3".to_string(), OutputType::Info);

    // Content should preserve newlines and formatting
    assert_eq!(output.content, "Line 1\nLine 2\nLine 3");
    assert!(
        output.content.contains('\n'),
        "Content should preserve formatting"
    );
}

/// Test OutputType variants
#[test]
fn test_output_type_variants() {
    // Test all OutputType variants exist and are distinct
    let success = OutputType::Success;
    let error = OutputType::Error;
    let info = OutputType::Info;
    let warning = OutputType::Warning;

    // Verify they are different types
    assert_ne!(format!("{:?}", success), format!("{:?}", error));
    assert_ne!(format!("{:?}", success), format!("{:?}", info));
    assert_ne!(format!("{:?}", success), format!("{:?}", warning));
}

/// Test OutputType Display implementation
#[test]
fn test_output_type_display() {
    assert_eq!(format!("{}", OutputType::Success), "Success");
    assert_eq!(format!("{}", OutputType::Error), "Error");
    assert_eq!(format!("{}", OutputType::Info), "Info");
    assert_eq!(format!("{}", OutputType::Warning), "Warning");
}

/// Test ExecutionStatus variants
#[test]
fn test_execution_status_variants() {
    // Test all ExecutionStatus variants exist and are distinct
    let pending = ExecutionStatus::Pending;
    let in_progress = ExecutionStatus::InProgress;
    let completed = ExecutionStatus::Completed;
    let failed = ExecutionStatus::Failed;
    let cancelled = ExecutionStatus::Cancelled;

    // Verify they are different types
    assert_ne!(format!("{:?}", pending), format!("{:?}", in_progress));
    assert_ne!(format!("{:?}", pending), format!("{:?}", completed));
    assert_ne!(format!("{:?}", pending), format!("{:?}", failed));
    assert_ne!(format!("{:?}", pending), format!("{:?}", cancelled));
}

/// Test ExecutionStatus Display implementation
#[test]
fn test_execution_status_display() {
    assert_eq!(format!("{}", ExecutionStatus::Pending), "Pending");
    assert_eq!(format!("{}", ExecutionStatus::InProgress), "InProgress");
    assert_eq!(format!("{}", ExecutionStatus::Completed), "Completed");
    assert_eq!(format!("{}", ExecutionStatus::Failed), "Failed");
    assert_eq!(format!("{}", ExecutionStatus::Cancelled), "Cancelled");
}

/// Test HttpResponse with empty headers
#[test]
fn test_http_response_empty_headers() {
    let response = HttpResponse::builder()
        .status_code(200)
        .status_text("OK".to_string())
        .headers(HashMap::new())
        .body("".to_string())
        .execution_time_ms(50)
        .request_id("req-empty".to_string())
        .build();

    assert!(response.headers.is_empty());
    assert_eq!(response.status_code, 200);
}

/// Test HttpResponse with large body
#[test]
fn test_http_response_large_body() {
    let large_body = "x".repeat(1000);

    let response = HttpResponse::builder()
        .status_code(200)
        .status_text("OK".to_string())
        .headers(HashMap::new())
        .body(large_body.clone())
        .execution_time_ms(200)
        .request_id("req-large".to_string())
        .build();

    assert_eq!(response.body.len(), 1000);
    assert!(response.body.starts_with("x"));
    assert!(response.body.ends_with("x"));
}
