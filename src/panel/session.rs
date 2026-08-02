//! Response panel session state.
//!
//! Holds the most recent [`HttpRequest`]/[`HttpResponse`] pair plus execution
//! state, so the panel can persist across file edits and support re-run/cancel
//! (US5/US4).

use crate::{ExecutionError, ExecutionStatus, HttpRequest, HttpResponse};

/// Session state for the response panel.
#[derive(Debug, Clone)]
pub struct ResponsePanelSession {
    /// The request last executed (or stored).
    pub request: Option<HttpRequest>,
    /// The response last completed, if any.
    pub response: Option<HttpResponse>,
    /// The last error encountered, if the last run failed.
    pub last_error: Option<ExecutionError>,
    /// Current execution status.
    pub status: ExecutionStatus,
    /// Whether a request is currently in flight.
    pub is_in_flight: bool,
    /// Whether the last in-flight request was cancelled.
    pub last_cancelled: bool,
}

impl ResponsePanelSession {
    /// A fresh, empty session.
    pub fn new() -> Self {
        Self {
            request: None,
            response: None,
            last_error: None,
            status: ExecutionStatus::Pending,
            is_in_flight: false,
            last_cancelled: false,
        }
    }

    /// Whether the session holds a previously executed request.
    pub fn has_request(&self) -> bool {
        self.request.is_some()
    }

    /// Begin a new execution for `request`.
    pub fn begin(&mut self, request: HttpRequest) {
        self.request = Some(request);
        self.status = ExecutionStatus::InProgress;
        self.is_in_flight = true;
        self.last_cancelled = false;
        self.last_error = None;
    }

    /// Record a successful completion.
    pub fn complete(&mut self, response: HttpResponse) {
        self.response = Some(response);
        self.status = ExecutionStatus::Completed;
        self.is_in_flight = false;
        self.last_error = None;
    }

    /// Record a failure.
    pub fn fail(&mut self, error: ExecutionError) {
        self.status = ExecutionStatus::Failed;
        self.is_in_flight = false;
        self.last_error = Some(error);
    }

    /// Acknowledge a cancellation request.
    pub fn cancel(&mut self) {
        self.status = ExecutionStatus::Cancelled;
        self.is_in_flight = false;
        self.last_cancelled = true;
    }

    /// Return the last stored request for re-run, ignoring the cursor.
    pub fn last_request(&self) -> Option<&HttpRequest> {
        self.request.as_ref()
    }
}

impl Default for ResponsePanelSession {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request_parser::HttpRequestBuilder;

    fn request() -> HttpRequest {
        HttpRequestBuilder::new()
            .method(crate::HttpMethod::GET)
            .url("https://example.com".to_string())
            .build()
    }

    #[test]
    fn fresh_session_is_pending() {
        let s = ResponsePanelSession::new();
        assert_eq!(s.status, ExecutionStatus::Pending);
        assert!(!s.has_request());
        assert!(!s.is_in_flight);
    }

    #[test]
    fn begin_marks_in_progress() {
        let mut s = ResponsePanelSession::new();
        s.begin(request());
        assert_eq!(s.status, ExecutionStatus::InProgress);
        assert!(s.is_in_flight);
        assert!(s.has_request());
    }

    #[test]
    fn complete_clears_in_flight() {
        let mut s = ResponsePanelSession::new();
        s.begin(request());
        s.complete(HttpResponse::builder().build());
        assert_eq!(s.status, ExecutionStatus::Completed);
        assert!(!s.is_in_flight);
        assert!(s.response.is_some());
    }

    #[test]
    fn fail_stores_error() {
        let mut s = ResponsePanelSession::new();
        s.begin(request());
        s.fail(ExecutionError::NetworkError("down".to_string()));
        assert_eq!(s.status, ExecutionStatus::Failed);
        assert!(s.last_error.is_some());
    }

    #[test]
    fn cancel_sets_last_cancelled() {
        let mut s = ResponsePanelSession::new();
        s.begin(request());
        s.cancel();
        assert_eq!(s.status, ExecutionStatus::Cancelled);
        assert!(s.last_cancelled);
        assert!(!s.is_in_flight);
    }

    #[test]
    fn last_request_ignores_cursor_by_retaining_stored() {
        let mut s = ResponsePanelSession::new();
        s.begin(request());
        assert!(s.last_request().is_some());
        assert_eq!(s.last_request().unwrap().url, "https://example.com");
    }
}
