//! Unit tests for HTTP request parser
//!
//! This module contains test-first tests for the request parser components.
//! Tests are written following the Red-Green-Refactor TDD cycle.

// Integration test for the library - we need to add this to make types available
extern crate zed_rest_client;

use zed_rest_client::variables::auth::AuthDirective;
use zed_rest_client::{CursorPosition, FileContext, HttpMethod, HttpRequest};

/// Test HttpMethod enum variants construction and validation
#[test]
fn test_http_method_variants() {
    // Test standard HTTP methods
    let get_method = HttpMethod::GET;
    let post_method = HttpMethod::POST;
    let put_method = HttpMethod::PUT;
    let delete_method = HttpMethod::DELETE;
    let patch_method = HttpMethod::PATCH;
    let head_method = HttpMethod::HEAD;
    let options_method = HttpMethod::OPTIONS;

    // Verify each method can be constructed
    assert!(matches!(get_method, HttpMethod::GET));
    assert!(matches!(post_method, HttpMethod::POST));
    assert!(matches!(put_method, HttpMethod::PUT));
    assert!(matches!(delete_method, HttpMethod::DELETE));
    assert!(matches!(patch_method, HttpMethod::PATCH));
    assert!(matches!(head_method, HttpMethod::HEAD));
    assert!(matches!(options_method, HttpMethod::OPTIONS));
}

/// Test HttpMethod from string parsing
#[test]
fn test_http_method_from_string() {
    // Test parsing valid HTTP methods
    assert_eq!(HttpMethod::parse("GET"), Some(HttpMethod::GET));
    assert_eq!(HttpMethod::parse("POST"), Some(HttpMethod::POST));
    assert_eq!(HttpMethod::parse("PUT"), Some(HttpMethod::PUT));
    assert_eq!(HttpMethod::parse("DELETE"), Some(HttpMethod::DELETE));
    assert_eq!(HttpMethod::parse("PATCH"), Some(HttpMethod::PATCH));
    assert_eq!(HttpMethod::parse("HEAD"), Some(HttpMethod::HEAD));
    assert_eq!(HttpMethod::parse("OPTIONS"), Some(HttpMethod::OPTIONS));

    // Test case insensitivity
    assert_eq!(HttpMethod::parse("get"), Some(HttpMethod::GET));
    assert_eq!(HttpMethod::parse("Get"), Some(HttpMethod::GET));

    // Test invalid methods
    assert_eq!(HttpMethod::parse("INVALID"), None);
    assert_eq!(HttpMethod::parse(""), None);
}

/// Test HttpMethod to string conversion
#[test]
fn test_http_method_to_string() {
    assert_eq!(HttpMethod::GET.to_string(), "GET");
    assert_eq!(HttpMethod::POST.to_string(), "POST");
    assert_eq!(HttpMethod::PUT.to_string(), "PUT");
    assert_eq!(HttpMethod::DELETE.to_string(), "DELETE");
    assert_eq!(HttpMethod::PATCH.to_string(), "PATCH");
    assert_eq!(HttpMethod::HEAD.to_string(), "HEAD");
    assert_eq!(HttpMethod::OPTIONS.to_string(), "OPTIONS");
}

/// Test CursorPosition validation
#[test]
fn test_cursor_position_validation() {
    // Test valid cursor position
    let cursor = CursorPosition::new(10, 5);
    assert_eq!(cursor.line, 10);
    assert_eq!(cursor.column, 5);

    // Test zero values are valid
    let cursor_zero = CursorPosition::new(0, 0);
    assert_eq!(cursor_zero.line, 0);
    assert_eq!(cursor_zero.column, 0);
}

/// Test HttpRequest construction and validation
#[test]
fn test_http_request_construction() {
    let url = "https://api.example.com/users".to_string();
    let method = HttpMethod::GET;
    let headers = std::collections::HashMap::new();

    let request = HttpRequest::builder()
        .method(method.clone())
        .url(url.clone())
        .http_version("HTTP/1.1".to_string())
        .headers(headers)
        .body(None)
        .line_range((0, 1))
        .build();

    assert_eq!(request.method, method);
    assert_eq!(request.url, url);
    assert_eq!(request.http_version, "HTTP/1.1");
    assert!(request.headers.is_empty());
    assert!(request.body.is_none());
    assert_eq!(request.line_range, (0, 1));
}

/// Test HttpRequest with all fields populated
#[test]
fn test_http_request_with_all_fields() {
    let mut headers = std::collections::HashMap::new();
    headers.insert("Content-Type".to_string(), "application/json".to_string());
    headers.insert("Authorization".to_string(), "Bearer token123".to_string());

    let body = Some("{\"name\":\"John\"}".to_string());

    let request = HttpRequest::builder()
        .method(HttpMethod::POST)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(headers.clone())
        .body(body.clone())
        .line_range((5, 10))
        .name(Some("CreateUser".to_string()))
        .build();

    assert_eq!(request.method, HttpMethod::POST);
    assert_eq!(request.url, "https://api.example.com/users");
    assert_eq!(request.headers, headers);
    assert_eq!(request.body, body);
    assert_eq!(request.line_range, (5, 10));
    assert_eq!(request.name, Some("CreateUser".to_string()));
}

/// Test HttpRequest validation - valid URL
#[test]
fn test_http_request_valid_url() {
    let request = HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(None)
        .line_range((0, 1))
        .build();

    assert!(request.is_valid_url());
}

/// Test HttpRequest validation - invalid URL
#[test]
fn test_http_request_invalid_url() {
    let request = HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("not-a-valid-url".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(None)
        .line_range((0, 1))
        .build();

    assert!(!request.is_valid_url());
}

/// Test HttpRequest validation - POST requires body
#[test]
fn test_http_request_post_requires_body() {
    let request = HttpRequest::builder()
        .method(HttpMethod::POST)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(None)
        .line_range((0, 1))
        .build();

    assert!(!request.has_required_body());
}

/// Test HttpRequest validation - POST with body is valid
#[test]
fn test_http_request_post_with_body() {
    let request = HttpRequest::builder()
        .method(HttpMethod::POST)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(Some("{\"name\":\"John\"}".to_string()))
        .line_range((0, 5))
        .build();

    assert!(request.has_required_body());
}

/// Test FileContext construction
#[test]
fn test_file_context_construction() {
    let path = "/path/to/test.http".to_string();
    let content = "GET https://api.example.com/users HTTP/1.1".to_string();
    let language = "http".to_string();
    let requests = vec![];

    let file_context = FileContext::new(path.clone(), content.clone(), language.clone(), requests);

    assert_eq!(file_context.path, path);
    assert_eq!(file_context.content, content);
    assert_eq!(file_context.language, language);
    assert!(file_context.requests.is_empty());
}

/// Test FileContext with multiple requests
#[test]
fn test_file_context_with_requests() {
    let request1 = HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(None)
        .line_range((0, 1))
        .build();

    let request2 = HttpRequest::builder()
        .method(HttpMethod::POST)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(Some("{}".to_string()))
        .line_range((3, 7))
        .build();

    let file_context = FileContext::new(
        "/path/to/test.http".to_string(),
        "GET https://api.example.com/users HTTP/1.1\n###\nPOST https://api.example.com/users HTTP/1.1\n\n{}".to_string(),
        "http".to_string(),
        vec![request1, request2],
    );

    assert_eq!(file_context.requests.len(), 2);
}

/// Test FileContext request ordering by line number
#[test]
fn test_file_context_request_ordering() {
    let request2 = HttpRequest::builder()
        .method(HttpMethod::POST)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(Some("{}".to_string()))
        .line_range((5, 9))
        .build();

    let request1 = HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(None)
        .line_range((0, 1))
        .build();

    // FileContext should order requests by line number
    let file_context = FileContext::new(
        "/path/to/test.http".to_string(),
        "content".to_string(),
        "http".to_string(),
        vec![request2, request1], // Intentionally out of order
    );

    assert_eq!(file_context.requests.len(), 2);
    assert_eq!(file_context.requests[0].line_range, (0, 1));
    assert_eq!(file_context.requests[1].line_range, (5, 9));
}

/// Test request separator detection (###)
#[test]
fn test_request_separator_detection() {
    let content = r#"GET https://api.example.com/users HTTP/1.1
###
POST https://api.example.com/users HTTP/1.1
Content-Type: application/json

{}"#;

    let separators = FileContext::find_separators(content);

    assert_eq!(separators.len(), 1);
    assert_eq!(separators[0], 1); // Second line (0-indexed)
}

/// Test request separator detection with multiple separators
#[test]
fn test_multiple_separator_detection() {
    let content = r#"GET https://api.example.com/users HTTP/1.1
###
POST https://api.example.com/users HTTP/1.1
###
DELETE https://api.example.com/users/1 HTTP/1.1"#;

    let separators = FileContext::find_separators(content);

    assert_eq!(separators.len(), 2);
    assert_eq!(separators[0], 1);
    assert_eq!(separators[1], 3);
}

/// Test cursor-to-request mapping when cursor is on request line
#[test]
fn test_cursor_to_request_mapping_on_request() {
    let request1 = HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(None)
        .line_range((0, 2))
        .build();

    let request2 = HttpRequest::builder()
        .method(HttpMethod::POST)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(Some("{}".to_string()))
        .line_range((3, 6))
        .build();

    let file_context = FileContext::new(
        "/path/to/test.http".to_string(),
        "content".to_string(),
        "http".to_string(),
        vec![request1, request2],
    );

    // Cursor on line 1 should map to request1
    let cursor = CursorPosition::new(1, 0);
    let found_request = file_context.find_request_at_cursor(cursor);

    assert!(found_request.is_some());
    assert_eq!(found_request.unwrap().method, HttpMethod::GET);
}

/// Test cursor-to-request mapping when cursor is between requests
#[test]
fn test_cursor_between_requests() {
    let request1 = HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(None)
        .line_range((0, 1))
        .build();

    let request2 = HttpRequest::builder()
        .method(HttpMethod::POST)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(Some("{}".to_string()))
        .line_range((5, 8))
        .build();

    let file_context = FileContext::new(
        "/path/to/test.http".to_string(),
        "content".to_string(),
        "http".to_string(),
        vec![request1, request2],
    );

    // Cursor on line 3 (between requests) should return None
    let cursor = CursorPosition::new(3, 0);
    let found_request = file_context.find_request_at_cursor(cursor);

    assert!(found_request.is_none());
}

/// Test cursor-to-request mapping finds nearest request when not directly on request
#[test]
fn test_cursor_find_nearest_request() {
    let request1 = HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(None)
        .line_range((0, 2))
        .build();

    let request2 = HttpRequest::builder()
        .method(HttpMethod::POST)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(Some("{}".to_string()))
        .line_range((10, 14))
        .build();

    let file_context = FileContext::new(
        "/path/to/test.http".to_string(),
        "content".to_string(),
        "http".to_string(),
        vec![request1, request2],
    );

    // Cursor on line 5 should find nearest request (request1)
    let cursor = CursorPosition::new(5, 0);
    let found_request = file_context.find_nearest_request(cursor);

    assert!(found_request.is_some());
    assert_eq!(found_request.unwrap().method, HttpMethod::GET);
}

/// Test parsing simple GET request from content
#[test]
fn test_parse_simple_get_request() {
    let content = "GET https://api.example.com/users HTTP/1.1";

    let result = FileContext::parse_request_from_line(content, 0);

    assert!(result.is_ok());
    let request = result.unwrap();
    assert_eq!(request.method, HttpMethod::GET);
    assert_eq!(request.url, "https://api.example.com/users");
    assert_eq!(request.http_version, "HTTP/1.1");
}

// ──────────────────────────────────────────────────────────────────────
// Phase 2: Foundational tests — T006, T007, T008 (RED)
// ──────────────────────────────────────────────────────────────────────

/// T006 RED: parse_file on a 3-block file produces 3 requests
#[test]
fn test_parse_file_three_blocks() {
    let content = r#"GET https://api.example.com/items/1 HTTP/1.1

###
POST https://api.example.com/items HTTP/1.1
Content-Type: application/json

{"name": "test"}

###
PUT https://api.example.com/items/1 HTTP/1.1
Content-Type: application/json

{"name": "updated"}"#;

    let requests = FileContext::parse_file(content);
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0].method, HttpMethod::GET);
    assert_eq!(requests[0].url, "https://api.example.com/items/1");
    assert_eq!(requests[1].method, HttpMethod::POST);
    assert_eq!(requests[1].url, "https://api.example.com/items");
    assert_eq!(requests[2].method, HttpMethod::PUT);
    assert_eq!(requests[2].url, "https://api.example.com/items/1");
}

/// T006 RED: parse_file single request (no ###) produces 1 request
#[test]
fn test_parse_file_single_request_no_separator() {
    let content = "GET https://api.example.com/users HTTP/1.1\nAccept: application/json\n";

    let requests = FileContext::parse_file(content);
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, HttpMethod::GET);
}

/// T006 RED: parse_file empty file produces 0 requests
#[test]
fn test_parse_file_empty_file() {
    let requests = FileContext::parse_file("");
    assert_eq!(requests.len(), 0);
}

/// T006 RED: parse_file comment-only file produces 0 requests
#[test]
fn test_parse_file_comment_only() {
    let content = "# This is a comment\n# Another comment line\n";

    let requests = FileContext::parse_file(content);
    assert_eq!(requests.len(), 0);
}

/// T006 RED: parse_file trailing ### without block produces no extra request
#[test]
fn test_parse_file_trailing_separator() {
    let content = r#"GET https://api.example.com/users HTTP/1.1

###

POST https://api.example.com/items HTTP/1.1

###"#;

    let requests = FileContext::parse_file(content);
    assert_eq!(requests.len(), 2);
}

/// T006 RED: parse_file malformed block skipped with no panic
#[test]
fn test_parse_file_malformed_block_skipped() {
    let content = r#"GET https://api.example.com/valid HTTP/1.1

###
INVALID
INVALID

###
POST https://api.example.com/also-valid HTTP/1.1"#;

    let requests = FileContext::parse_file(content);
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].url, "https://api.example.com/valid");
    assert_eq!(requests[1].url, "https://api.example.com/also-valid");
}

/// T006 RED: parse_file file starting with ###
#[test]
fn test_parse_file_starts_with_separator() {
    let content = r#"###
POST https://api.example.com/items HTTP/1.1"#;

    let requests = FileContext::parse_file(content);
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, HttpMethod::POST);
}

/// T007 RED: file_number assigned sequentially (0-based)
#[test]
fn test_file_number_sequential() {
    let content = r#"GET https://api.example.com/first HTTP/1.1

###
POST https://api.example.com/second HTTP/1.1

###
PUT https://api.example.com/third HTTP/1.1"#;

    let requests = FileContext::parse_file(content);
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0].file_number, 0);
    assert_eq!(requests[1].file_number, 1);
    assert_eq!(requests[2].file_number, 2);
}

/// T007 RED: file_number stable across re-parses
#[test]
fn test_file_number_stable_across_reparses() {
    let content = r#"GET https://api.example.com/first HTTP/1.1

###
POST https://api.example.com/second HTTP/1.1"#;

    let requests1 = FileContext::parse_file(content);
    let requests2 = FileContext::parse_file(content);
    assert_eq!(requests1[0].file_number, requests2[0].file_number);
    assert_eq!(requests1[1].file_number, requests2[1].file_number);
}

/// T008 RED: find_request_by_number returns correct request
#[test]
fn test_find_request_by_number_found() {
    let request1 = HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(None)
        .line_range((0, 1))
        .build();

    let request2 = HttpRequest::builder()
        .method(HttpMethod::POST)
        .url("https://api.example.com/users".to_string())
        .http_version("HTTP/1.1".to_string())
        .headers(std::collections::HashMap::new())
        .body(Some("{}".to_string()))
        .line_range((3, 6))
        .build();

    let file_context = FileContext::new(
        "/path/to/test.http".to_string(),
        "content".to_string(),
        "http".to_string(),
        vec![request1, request2],
    );

    let found = file_context.find_request_by_number(0);
    assert!(found.is_some());
    assert_eq!(found.unwrap().method, HttpMethod::GET);

    let found = file_context.find_request_by_number(1);
    assert!(found.is_some());
    assert_eq!(found.unwrap().method, HttpMethod::POST);
}

/// T008 RED: find_request_by_number out-of-range returns None
#[test]
fn test_find_request_by_number_out_of_range() {
    let file_context = FileContext::new(
        "/path/to/test.http".to_string(),
        "content".to_string(),
        "http".to_string(),
        vec![],
    );

    assert!(file_context.find_request_by_number(0).is_none());
    assert!(file_context.find_request_by_number(999).is_none());
}

/// Test parsing POST request with headers and body
#[test]
fn test_parse_post_request_with_headers_and_body() {
    let lines = vec![
        "POST https://api.example.com/users HTTP/1.1",
        "Content-Type: application/json",
        "",
        "{\"name\":\"John\"}",
    ];

    let result = FileContext::parse_request_block(&lines, 0);

    assert!(result.is_ok());
    let request = result.unwrap();
    assert_eq!(request.method, HttpMethod::POST);
    assert_eq!(request.url, "https://api.example.com/users");
    assert!(request.headers.contains_key("Content-Type"));
    assert_eq!(request.body, Some("{\"name\":\"John\"}".to_string()));
}

// ──────────────────────────────────────────────────────────────────────
// Phase 8: T048 RED — separator_indexes tests
// ──────────────────────────────────────────────────────────────────────

/// T048 RED: separator_indexes maps ### lines to following request file_numbers
#[test]
fn test_separator_indexes_populated() {
    let content = r#"GET https://api.example.com/first HTTP/1.1

###

POST https://api.example.com/second HTTP/1.1

###

PUT https://api.example.com/third HTTP/1.1"#;

    let ctx = FileContext::from_content(
        "/test.http".to_string(),
        content.to_string(),
        "http".to_string(),
    );

    assert_eq!(ctx.separator_indexes.len(), 2);
    assert_eq!(ctx.separator_indexes.get(&2), Some(&1));
    assert_eq!(ctx.separator_indexes.get(&6), Some(&2));
}

/// T048 RED: separator_indexes handles files with no separators
#[test]
fn test_separator_indexes_no_separators() {
    let content = "GET https://api.example.com/users HTTP/1.1\n";

    let ctx = FileContext::from_content(
        "/test.http".to_string(),
        content.to_string(),
        "http".to_string(),
    );

    assert!(ctx.separator_indexes.is_empty());
}

/// T048 RED: separator_indexes is empty for empty files
#[test]
fn test_separator_indexes_empty_file() {
    let ctx =
        FileContext::from_content("/test.http".to_string(), String::new(), "http".to_string());

    assert!(ctx.separator_indexes.is_empty());
}

/// T049 RED: no_requests_message returns expected string
#[test]
fn test_no_requests_message() {
    assert_eq!(
        FileContext::no_requests_message(),
        "No requests found in file."
    );
}

// ──────────────────────────────────────────────────────────────────────
// Phase 6 (US4, T028): `@name = response.body.path` capture declarations
// ──────────────────────────────────────────────────────────────────────

/// T028 RED: declaration lines preceding a request register ordered CaptureDefs.
#[test]
fn test_parse_capture_decl_before_request() {
    let lines = vec![
        "@token = response.body.token",
        "GET https://api.example.com/login HTTP/1.1",
    ];
    let result = FileContext::parse_request_block(&lines, 3);
    assert!(result.is_ok());
    let request = result.unwrap();
    assert_eq!(request.capture_defs().len(), 1);
    assert_eq!(request.capture_defs()[0].name, "token");
    assert_eq!(request.capture_defs()[0].path, "token");
    assert_eq!(request.url, "https://api.example.com/login");
    assert_eq!(request.line_range.0, 3);
}

/// T028 RED: dotted paths and `[n]` indices parse into ordered CaptureDefs.
#[test]
fn test_parse_capture_decl_with_array_index() {
    let lines = vec![
        "@items_id = response.body.items[0].id",
        "GET https://api.example.com/list HTTP/1.1",
    ];
    let result = FileContext::parse_request_block(&lines, 0);
    assert!(result.is_ok());
    let request = result.unwrap();
    let defs = request.capture_defs();
    assert_eq!(defs.len(), 1);
    assert_eq!(defs[0].name, "items_id");
    assert_eq!(defs[0].path, "items[0].id");
}

/// T028 RED: declaration lines after the body (quickstart scenario 7 shape).
#[test]
fn test_parse_capture_decl_after_body() {
    let lines = vec![
        "POST https://api.example.com/login HTTP/1.1",
        "Content-Type: application/json",
        "",
        "{}",
        "@token = response.body.token",
    ];
    let result = FileContext::parse_request_block(&lines, 0);
    assert!(result.is_ok());
    let request = result.unwrap();
    assert_eq!(request.body.as_deref(), Some("{}"));
    assert_eq!(request.capture_defs().len(), 1);
    assert_eq!(request.capture_defs()[0].name, "token");
}

/// T028 RED: parse_file attaches captures per-block; unrelated blocks are clean.
#[test]
fn test_parse_file_captures_ordered_per_block() {
    let content = r#"@token = response.body.token
POST https://api.example.com/login HTTP/1.1

{}

###
GET https://api.example.com/profile HTTP/1.1"#;

    let requests = FileContext::parse_file(content);
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].capture_defs().len(), 1);
    assert_eq!(requests[0].capture_defs()[0].name, "token");
    assert!(requests[1].capture_defs().is_empty());
}

// ──────────────────────────────────────────────────────────────────────
// Phase 7 (US5, T034): `@auth` directive parsing
// ──────────────────────────────────────────────────────────────────────

/// T034 RED: `@auth basic <user> <pass>` (with variables) parses into a Basic
/// directive whose credentials keep their `{{...}}` refs for dispatch-time
/// resolution.
#[test]
fn test_parse_auth_basic_directive() {
    let lines = vec![
        "@auth basic {{username}} {{password}}",
        "GET https://api.example.com/secure HTTP/1.1",
    ];
    let result = FileContext::parse_request_block(&lines, 0);
    assert!(result.is_ok());
    let request = result.unwrap();
    let auth = request.auth_directive().expect("basic directive expected");
    match auth {
        AuthDirective::Basic { username, password } => {
            assert_eq!(username, "{{username}}");
            assert_eq!(password, "{{password}}");
        }
        _ => panic!("expected AuthDirective::Basic"),
    }
}

/// T034 RED: `@auth bearer <token>` produces a Bearer directive.
#[test]
fn test_parse_auth_bearer_directive() {
    let lines = vec![
        "@auth bearer {{token}}",
        "GET https://api.example.com/me HTTP/1.1",
    ];
    let request = FileContext::parse_request_block(&lines, 0).expect("parse ok");
    match request.auth_directive().expect("bearer directive expected") {
        AuthDirective::Bearer { token } => {
            assert_eq!(token, "{{token}}");
        }
        _ => panic!("expected AuthDirective::Bearer"),
    }
}

/// T034 RED: `@auth none` maps to the explicit `None` scheme (distinct from a
/// block that declares no `@auth` at all).
#[test]
fn test_parse_auth_none_directive() {
    let lines = vec!["@auth none", "GET https://api.example.com/open HTTP/1.1"];
    let request = FileContext::parse_request_block(&lines, 0).expect("parse ok");
    assert!(matches!(
        request.auth_directive(),
        Some(AuthDirective::None)
    ));
}

/// T034 RED: a request without any `@auth` line has no directive.
#[test]
fn test_missing_auth_line_yields_no_directive() {
    let lines = vec!["GET https://api.example.com/plain HTTP/1.1"];
    let request = FileContext::parse_request_block(&lines, 0).expect("parse ok");
    assert!(request.auth_directive().is_none());
}

/// T034 RED: a bare `@auth` with no scheme yields an `InvalidSyntax` parse
/// error instead of silently swallowing the request line.
#[test]
fn test_malformed_auth_line_surfaces_parse_error() {
    let lines = vec!["@auth", "GET https://api.example.com/x HTTP/1.1"];
    let result = FileContext::parse_request_block(&lines, 0);
    let err = result.unwrap_err();
    assert!(matches!(
        err,
        zed_rest_client::RequestParseError::InvalidSyntax(_)
    ));
}

/// T034 RED: an unknown `@auth` scheme (e.g. `apikey`) does not parse as a
/// directive; the block fails rather than silently dropping the line.
#[test]
fn test_unknown_auth_scheme_surfaces_parse_error() {
    let lines = vec![
        "@auth apikey abc123",
        "GET https://api.example.com/x HTTP/1.1",
    ];
    assert!(FileContext::parse_request_block(&lines, 0).is_err());
}
