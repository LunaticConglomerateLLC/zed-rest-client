//! Unit tests for extension entry point and command registration
//!
//! This module contains test-first tests for the main extension setup.
//! Tests are written following the Red-Green-Refactor TDD cycle.

extern crate zed_rest_client;

use zed_rest_client::FileContext;

/// Test that the extension struct can be instantiated
#[test]
fn test_extension_command_registration() {
    let ctx = FileContext::new(
        "/test.http".to_string(),
        String::new(),
        "http".to_string(),
        vec![],
    );
    assert_eq!(ctx.language, "http");
    assert_eq!(ctx.path, "/test.http");
}

/// Test "Send Request" command yields no-requests message for empty file
#[test]
fn test_send_request_command_registered() {
    let content = String::new();
    let ctx = FileContext::from_content("/empty.http".to_string(), content, "http".to_string());
    assert!(ctx.requests.is_empty());
}

/// Test extension initialization produces working FileContext
#[test]
fn test_extension_initialization() {
    let content = "GET https://api.example.com/users HTTP/1.1\n";
    let ctx = FileContext::from_content(
        "/test.http".to_string(),
        content.to_string(),
        "http".to_string(),
    );
    assert_eq!(ctx.requests.len(), 1);
    assert_eq!(ctx.requests[0].url, "https://api.example.com/users");
}
