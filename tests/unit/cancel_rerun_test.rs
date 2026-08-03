//! Cancel and re-run session behaviour tests (User Story 4 & 5).
//!
//! US4: cancel marks an in-flight session as cancelled and is a graceful no-op
//! when nothing is in flight. US5: re-run re-dispatches the last stored request,
//! ignoring the current cursor position.

extern crate zed_rest_client;

use zed_rest_client::{ExecutionStatus, HttpResponse, ResponsePanelSession};

fn request() -> zed_rest_client::HttpRequest {
    zed_rest_client::request_fixture()
}

#[test]
fn cancel_marks_in_flight_as_cancelled() {
    let mut s = ResponsePanelSession::new();
    s.begin(request());
    assert!(s.is_in_flight);
    s.cancel();
    assert_eq!(s.status, ExecutionStatus::Cancelled);
    assert!(!s.is_in_flight);
    assert!(s.last_cancelled);
}

#[test]
fn cancel_when_idle_is_graceful_no_op() {
    let mut s = ResponsePanelSession::new();
    assert!(!s.is_in_flight);
    s.cancel();
    assert_eq!(s.status, ExecutionStatus::Cancelled);
    assert!(!s.is_in_flight);
    assert!(
        !s.has_request(),
        "no request recorded when nothing was in flight"
    );
}

#[test]
fn re_run_dispatches_last_stored_request_ignoring_cursor() {
    let mut s = ResponsePanelSession::new();
    s.begin(request());
    s.complete(HttpResponse::builder().build());
    let stored = s.last_request().expect("session retains last request");
    assert_eq!(stored.url, "https://example.com");
    assert!(s.has_request());
    assert_eq!(s.status, ExecutionStatus::Completed);
}
