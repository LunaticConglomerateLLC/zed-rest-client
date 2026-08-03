//! End-to-end integration tests for the native HTTP execution engine
//! (User Story 1, Task T067).
//!
//! These exercise the full native path: domain `HttpRequest` → host
//! `http_client::HttpRequest` → (network) → domain `HttpResponse`, plus the
//! best-effort `200/OK` status convention noted in `research.md`.
//!
//! The live-network test (`send_request_end_to_end_via_native_engine`) requires
//! outbound HTTPS and so is tagged with `#[cfg(feature = "integration_live")]`;
//! `cargo test` runs the deterministic, offline-safe assertions unconditionally.

extern crate zed_rest_client;

#[cfg(feature = "integration_live")]
use zed_rest_client::http::executor::execute_native_limited;
use zed_rest_client::{
    ExecutionError, ExecutionStatus, HttpMethod, HttpRequest, NativeHttpRequest, RequestExecution,
};

/// Build a minimal GET `HttpRequest` for httpbin.
fn get_httpbin() -> HttpRequest {
    HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("https://httpbin.org/get".to_string())
        .build()
}

/// The native engine must produce a `response` with `Completed` status and a
/// non-empty JSON body when the host is reachable (best-effort 200/OK status).
#[test]
#[cfg(feature = "integration_live")]
#[ignore = "requires live outbound HTTPS to httpbin.org"]
fn send_request_end_to_end_via_native_engine() {
    let mut exec = RequestExecution::new(get_httpbin());
    exec.execute("native", 10_485_760, None)
        .expect("native GET succeeds");
    assert_eq!(
        exec.status,
        ExecutionStatus::Completed,
        "status is Completed"
    );
    assert!(exec.is_successful());
    let response = exec.response.as_ref().expect("a response is produced");
    assert_eq!(response.status_code, 200, "best-effort 200 status");
    assert_eq!(response.status_text, "OK");
    assert!(!response.body.is_empty(), "httpbin returns a body");
}

/// The engine's conversion path must produce a valid host request for a live
/// GET without requiring network (representation-only, offline-safe).
#[test]
fn native_request_converts_for_host_fetch() {
    let request = get_httpbin();
    let native = NativeHttpRequest::try_from(&request).expect("GET converts");
    let zed_request = native.into_zed_request().expect("host request builds");
    // A well-formed host request carries the URL and method.
    assert_eq!(zed_request.url, "https://httpbin.org/get");
}

/// `execute_native_limited` must classify an unreachable host as a friendly
/// `NetworkError` rather than leaking a raw string (error-contract guarantee).
///
/// This runs against the real host `fetch`, so it requires the Zed host runtime
/// and is `#[ignore]`d by default (`cargo test`), exactly like the live happy
/// path test. Run with `--ignored` when executing inside the Zed host.
#[test]
#[cfg(feature = "integration_live")]
#[ignore = "requires the Zed host fetch() runtime"]
fn unreachable_host_surfaces_friendly_network_error() {
    // Clearly-bogus TLD forces a DNS resolution error on any host.
    let request = HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("https://nonexistent.invalid/".to_string())
        .build();
    let native = NativeHttpRequest::try_from(&request).expect("converts");
    let result = execute_native_limited(native, 0, "test:0".to_string(), 1024);
    match result {
        Err(ExecutionError::NetworkError(msg)) => {
            assert!(!msg.is_empty(), "message is not empty");
        }
        Ok(_) => panic!("expected a NetworkError for an unreachable host"),
        Err(other) => {
            // Timeout is also a friendly, acceptable outcome on some networks.
            assert!(
                matches!(other, ExecutionError::TimeoutError(_)),
                "expected NetworkError or TimeoutError, got {:?}",
                other
            );
        }
    }
}

/// A custom/unsupported method must fail fast inside the engine before any I/O
/// (offline-safe end-to-end contract check).
#[test]
fn unsupported_method_fails_before_io() {
    let mut request = get_httpbin();
    request.method = HttpMethod::Custom("PROPPATCH".to_string());
    let mut exec = RequestExecution::new(request);
    let err = exec
        .execute("native", 1024, None)
        .expect_err("unsupported method must fail");
    assert!(matches!(err, ExecutionError::UnsupportedMethod(_)));
    assert_eq!(exec.status, ExecutionStatus::Failed);
    assert!(exec.is_failed());
}
