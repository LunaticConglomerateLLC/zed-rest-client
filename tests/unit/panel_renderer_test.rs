//! Response panel unit tests (User Story 2).
//!
//! Verifies status-code colour mapping, header rendering, body dispatch by
//! `HttpResponseBodyKind`, render idempotency, and the `ResponsePanelSession`
//! persistence behaviour that keeps the panel visible across buffer edits.

extern crate zed_rest_client;

use zed_rest_client::{
    ExecutionStatus, HttpResponse, HttpResponseBodyKind, PanelRenderOptions, ResponsePanelSession,
};

fn response(status: u16, body: &str) -> HttpResponse {
    HttpResponse::builder()
        .status_code(status)
        .status_text(if status < 400 {
            "OK".into()
        } else {
            "Error".into()
        })
        .body(body.to_string())
        .execution_time_ms(42)
        .request_id("r1".to_string())
        .build()
}

#[test]
fn status_success_is_colored_green() {
    let out = zed_rest_client::render_response(&response(200, ""), &PanelRenderOptions::default());
    assert!(out.contains("\x1b[1;32m"), "2xx should be green: {out}");
}

#[test]
fn status_redirect_is_colored_yellow() {
    let out = zed_rest_client::render_response(&response(302, ""), &PanelRenderOptions::default());
    assert!(out.contains("\x1b[1;33m"), "3xx should be yellow: {out}");
}

#[test]
fn status_error_is_colored_red() {
    let out = zed_rest_client::render_response(&response(500, ""), &PanelRenderOptions::default());
    assert!(out.contains("\x1b[1;31m"), "5xx should be red: {out}");
}

#[test]
fn header_rows_render_key_value_pairs() {
    let mut r = response(200, "");
    r.headers
        .insert("Content-Type".into(), "application/json".into());
    r.headers.insert("X-Rate-Limit".into(), "100".into());
    let out = zed_rest_client::render_response(&r, &PanelRenderOptions::default());
    assert!(out.contains("application/json"), "{out}");
    assert!(out.contains("100"), "{out}");
}

#[test]
fn body_dispatches_by_kind() {
    let mut r = response(200, r#"{"a":1}"#);
    r.body_kind = HttpResponseBodyKind::Json;
    let out = zed_rest_client::render_response(&r, &PanelRenderOptions::default());
    assert!(
        out.contains("\x1b[34m{"),
        "JSON structural token should be blue: {out}"
    );
}

#[test]
fn binary_body_renders_placeholder() {
    let mut r = response(200, "");
    r.body_kind = HttpResponseBodyKind::Binary;
    let out = zed_rest_client::render_response(&r, &PanelRenderOptions::default());
    assert!(out.contains("Binary"), "{out}");
}

#[test]
fn idempotent_render_for_fixed_response() {
    let r = response(200, r#"{"k":"v"}"#);
    let a = zed_rest_client::render_response(&r, &PanelRenderOptions::default());
    let b = zed_rest_client::render_response(&r, &PanelRenderOptions::default());
    assert_eq!(a, b);
}

#[test]
fn session_persists_across_render_calls() {
    let mut session = ResponsePanelSession::new();
    assert_eq!(session.status, ExecutionStatus::Pending);
    session.begin(zed_rest_client::request_fixture());
    assert!(session.is_in_flight);
    session.complete(response(200, "{}"));
    assert_eq!(session.status, ExecutionStatus::Completed);
    assert!(!session.is_in_flight);
    assert!(session.response.is_some());
    assert!(session.last_request().is_some());
}
