//! Executor module
//!
//! This module handles HTTP request execution by delegating to external HTTP tools.

use crate::{ExecutionError, ExecutionStatus, HttpRequest, HttpResponse};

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

    /// Execute the request using external HTTP tool
    pub async fn execute(&mut self) -> Result<(), ExecutionError> {
        // Mark as in progress
        self.status = ExecutionStatus::InProgress;
        self.start_time = Some(chrono::Utc::now().timestamp());

        // TODO: In future phases, this will delegate to external HTTP tools like httpYac
        // For now, this is a placeholder that will be implemented in User Story 1 (T021)

        // Placeholder implementation
        Err(ExecutionError::ToolNotInstalled("httpYac".to_string()))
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
