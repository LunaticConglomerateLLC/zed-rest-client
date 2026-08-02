//! Response formatter module
//!
//! This module provides types for HTTP responses and terminal output formatting.

use chrono::Utc;
use std::collections::HashMap;
use std::fmt;

use crate::panel::renderer::HttpResponseBodyKind;

/// Represents the HTTP response received from an executed request
#[derive(Debug, Clone)]
pub struct HttpResponse {
    /// HTTP status code (e.g., 200, 404, 500)
    pub status_code: u16,
    /// HTTP status text (e.g., "OK", "Not Found")
    pub status_text: String,
    /// Response headers
    pub headers: HashMap<String, String>,
    /// Response body content
    pub body: String,
    /// Request execution time in milliseconds
    pub execution_time_ms: u64,
    /// Unique identifier for the request
    pub request_id: String,
    /// Classified body kind for rendering/saving
    pub body_kind: HttpResponseBodyKind,
    /// Whether the body was truncated at the display cap
    pub truncated: bool,
}

/// Builder for constructing HttpResponse instances
pub struct HttpResponseBuilder {
    status_code: Option<u16>,
    status_text: Option<String>,
    headers: HashMap<String, String>,
    body: String,
    execution_time_ms: Option<u64>,
    request_id: Option<String>,
    body_kind: Option<HttpResponseBodyKind>,
    truncated: Option<bool>,
}

impl HttpResponseBuilder {
    /// Create a new HttpResponse builder
    pub fn new() -> Self {
        Self {
            status_code: None,
            status_text: None,
            headers: HashMap::new(),
            body: String::new(),
            execution_time_ms: None,
            request_id: None,
            body_kind: None,
            truncated: None,
        }
    }

    /// Set the status code
    pub fn status_code(mut self, code: u16) -> Self {
        self.status_code = Some(code);
        self
    }

    /// Set the status text
    pub fn status_text(mut self, text: String) -> Self {
        self.status_text = Some(text);
        self
    }

    /// Set the response headers
    pub fn headers(mut self, headers: HashMap<String, String>) -> Self {
        self.headers = headers;
        self
    }

    /// Set the response body
    pub fn body(mut self, body: String) -> Self {
        self.body = body;
        self
    }

    /// Set the execution time
    pub fn execution_time_ms(mut self, time: u64) -> Self {
        self.execution_time_ms = Some(time);
        self
    }

    /// Set the request ID
    pub fn request_id(mut self, id: String) -> Self {
        self.request_id = Some(id);
        self
    }

    /// Set the classified body kind
    pub fn body_kind(mut self, kind: HttpResponseBodyKind) -> Self {
        self.body_kind = Some(kind);
        self
    }

    /// Set the truncation flag
    pub fn truncated(mut self, truncated: bool) -> Self {
        self.truncated = Some(truncated);
        self
    }

    /// Build the HttpResponse
    pub fn build(self) -> HttpResponse {
        HttpResponse {
            status_code: self.status_code.unwrap_or(200),
            status_text: self.status_text.unwrap_or_else(|| "OK".to_string()),
            headers: self.headers,
            body: self.body,
            execution_time_ms: self.execution_time_ms.unwrap_or(0),
            request_id: self.request_id.unwrap_or_else(|| "unknown".to_string()),
            body_kind: self.body_kind.unwrap_or(HttpResponseBodyKind::Text),
            truncated: self.truncated.unwrap_or(false),
        }
    }
}

impl HttpResponse {
    /// Create a new builder for constructing an HttpResponse
    pub fn builder() -> HttpResponseBuilder {
        HttpResponseBuilder::new()
    }

    /// Validate that the status code is within the valid range (100-599)
    pub fn is_valid_status_code(&self) -> bool {
        self.status_code >= 100 && self.status_code <= 599
    }

    /// Validate that the execution time is positive
    pub fn is_valid_execution_time(&self) -> bool {
        self.execution_time_ms > 0
    }
}

/// Enumeration of terminal output types for formatting
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputType {
    /// Successful request execution
    Success,
    /// Error message
    Error,
    /// Informational message
    Info,
    /// Warning message
    Warning,
}

impl fmt::Display for OutputType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OutputType::Success => write!(f, "Success"),
            OutputType::Error => write!(f, "Error"),
            OutputType::Info => write!(f, "Info"),
            OutputType::Warning => write!(f, "Warning"),
        }
    }
}

/// Represents formatted output for terminal display
#[derive(Debug, Clone)]
pub struct TerminalOutput {
    /// Formatted output content
    pub content: String,
    /// Type of output (success, error, info, warning)
    pub output_type: OutputType,
    /// When output was generated
    pub timestamp: i64,
}

impl TerminalOutput {
    /// Create new terminal output
    pub fn new(content: String, output_type: OutputType) -> Self {
        Self {
            content,
            output_type,
            timestamp: Utc::now().timestamp(),
        }
    }
}

/// Enumeration of possible execution states
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecutionStatus {
    /// Request queued for execution
    Pending,
    /// Request currently executing
    InProgress,
    /// Request completed successfully
    Completed,
    /// Request execution failed
    Failed,
    /// Request cancelled by user
    Cancelled,
}

impl fmt::Display for ExecutionStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExecutionStatus::Pending => write!(f, "Pending"),
            ExecutionStatus::InProgress => write!(f, "InProgress"),
            ExecutionStatus::Completed => write!(f, "Completed"),
            ExecutionStatus::Failed => write!(f, "Failed"),
            ExecutionStatus::Cancelled => write!(f, "Cancelled"),
        }
    }
}
