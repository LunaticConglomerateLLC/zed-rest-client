//! Contract tests for the native HTTP engine (User Story 1).
//!
//! Test-first per the constitution TDD mandate: these assert the public
//! contract between the domain request model and the Zed host `http_client`
//! representation, plus timeout/error-mapping guarantees.

extern crate zed_rest_client;

use zed_rest_client::{
    ExecutionError, ExecutionMode, ExecutionStatus, HttpMethod, HttpRequest, NativeHttpRequest,
    RequestExecution,
};

/// Build a minimal GET `HttpRequest`.
fn get(url: &str) -> HttpRequest {
    HttpRequest::builder().method(HttpMethod::GET).url(url.to_string()).build()
}

/// A GET request must convert to a valid native host request without error.
#[test]
fn native_request_builds_for_get() {
    let request = get("https://httpbin.org/get");
    let native = NativeHttpRequest::try_from(&request)
        .expect("supported GET method must convert");
    assert!(native.into_zed_request().is_ok());
}

/// A custom/unsupported method must surface as an unsupported-method error.
#[test]
fn custom_method_maps_to_unsupported_error() {
    let mut request = get("https://httpbin.org/get");
    request.method = HttpMethod::Custom("PROPPATCH".to_string());
    match NativeHttpRequest::try_from(&request) {
        Err(ExecutionError::UnsupportedMethod(m)) if m == "PROPPATCH" => {}
        other => panic!("expected UnsupportedMethod(PROPPATCH), got {:?}", other),
    }
}

/// Headers and body must round-trip into the native request representation.
#[test]
fn headers_and_body_round_trip() {
    let mut request = get("https://httpbin.org/post");
    request.method = HttpMethod::POST;
    let mut headers = std::collections::HashMap::new();
    headers.insert("content-type".to_string(), "application/json".to_string());
    request.headers = headers;
    request.body = Some("{\"a\":1}".to_string());

    let native = NativeHttpRequest::try_from(&request).expect("POST converts");
    assert!(native.headers.contains(&("content-type".to_string(), "application/json".to_string())));
    assert_eq!(native.body, Some(br#"{"a":1}"#.to_vec()));
}

/// A POST without a body must still produce a valid native request
/// (body present is optional in the host representation).
#[test]
fn post_without_body_builds_valid_request() {
    let mut request = get("https://httpbin.org/post");
    request.method = HttpMethod::POST;
    let native = NativeHttpRequest::try_from(&request).expect("POST without body converts");
    assert!(native.into_zed_request().is_ok());
}

/// CLI mode must surface a tool-not-installed error through the executor.
#[test]
fn cli_mode_falls_back_to_tool_not_installed() {
    let mut exec = RequestExecution::new(get("https://httpbin.org/get"));
    let err = exec
        .execute(ExecutionMode::Cli.as_str(), 1024)
        .expect_err("cli mode must be a stub error");
    match err {
        ExecutionError::ToolNotInstalled(tool) => assert_eq!(tool, "httpYac"),
        other => panic!("expected ToolNotInstalled(httpYac), got {:?}", other),
    }
}

/// A failed execution records `Failed` status and stores the error.
#[test]
fn failed_execution_records_status_failed() {
    let mut exec = RequestExecution::new(get("https://httpbin.org/get"));
    let _ = exec.execute(ExecutionMode::Cli.as_str(), 1024);
    assert_eq!(exec.status, ExecutionStatus::Failed);
    assert!(exec.error.is_some());
    assert!(exec.is_failed());
}

