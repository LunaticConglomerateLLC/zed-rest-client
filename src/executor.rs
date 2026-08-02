//! Executor module
//!
//! This module handles HTTP request execution. The default path is the native
//! engine backed by `zed_extension_api::http_client::fetch()` (see `http/`);
//! a CLI fallback exists behind a config flag.

use crate::http::executor::execute_native_limited;
use crate::{ExecutionError, ExecutionStatus, HttpRequest, HttpResponse, NativeHttpRequest};

/// Represents the context and state of a single request execution
#[derive(Debug, Clone)]
pub struct RequestExecution {
    /// The request being executed
    pub request: HttpRequest,
    /// Response if execution completed
    pub response: Option<HttpResponse>,
    /// Error if execution failed
    pub error: Option<ExecutionError>,
    /// Current execution status
    pub status: ExecutionStatus,
    /// Execution start time
    pub start_time: Option<i64>,
    /// Execution end time
    pub end_time: Option<i64>,
}

impl RequestExecution {
    /// Create a new request execution context
    pub fn new(request: HttpRequest) -> Self {
        Self {
            request,
            response: None,
            error: None,
            status: ExecutionStatus::Pending,
            start_time: None,
            end_time: None,
        }
    }

    /// Execute the request using the native engine.
    ///
    /// If `execution_mode` is `"cli"`, execution falls back to the legacy CLI
    /// path (not yet wired in this phase); native executes via the built-in
    /// `http_client::fetch()`. The body is bounded to `body_limit` bytes at
    /// dispatch time to avoid retaining huge responses in memory.
    ///
    /// Note: synchronous — `http_client::fetch()` is host-mediated and does not
    /// require an async runtime (see research.md).
    pub fn execute(&mut self, execution_mode: &str, body_limit: usize) -> Result<(), ExecutionError> {
        // Mark as in progress
        self.status = ExecutionStatus::InProgress;
        self.start_time = Some(chrono::Utc::now().timestamp());

        let native_request = match NativeHttpRequest::try_from(&self.request) {
            Ok(request) => request,
            Err(e) => return self.fail(e),
        };

        if execution_mode.eq_ignore_ascii_case("cli") {
            // Legacy CLI path retained for future wiring; not delegated here.
            return self.fail(ExecutionError::ToolNotInstalled("httpYac".to_string()));
        }

        let started = chrono::Utc::now();
        let execution_time_ms = started.timestamp_millis();
        let request_id = format!("{}:{}", self.request.file_number, self.request.line_range.0);

        let http_response = match execute_native_limited(
            native_request,
            execution_time_ms as u64,
            request_id,
            body_limit,
        ) {
            Ok(response) => response,
            Err(e) => return self.fail(e),
        };

        let mut response = http_response;
        let ended = chrono::Utc::now();
        response.execution_time_ms = (ended.timestamp_millis() - started.timestamp_millis()) as u64;

        self.response = Some(response);
        self.status = ExecutionStatus::Completed;
        self.end_time = Some(ended.timestamp());

        Ok(())
    }

    /// Mark the execution as failed, storing the error and the end time.
    fn fail(&mut self, error: ExecutionError) -> Result<(), ExecutionError> {
        self.error = Some(error.clone());
        self.status = ExecutionStatus::Failed;
        self.end_time = Some(chrono::Utc::now().timestamp());
        Err(error)
    }

    /// Check if the execution completed successfully
    pub fn is_successful(&self) -> bool {
        matches!(self.status, ExecutionStatus::Completed)
    }

    /// Check if the execution failed
    pub fn is_failed(&self) -> bool {
        matches!(self.status, ExecutionStatus::Failed)
    }
}
