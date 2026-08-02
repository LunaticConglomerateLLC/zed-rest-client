//! Error handling module
//!
//! This module provides error types for request parsing and execution errors.

use std::fmt;

/// Represents errors that can occur during HTTP request parsing
#[derive(Debug, Clone, PartialEq)]
pub enum RequestParseError {
    /// Invalid HTTP method syntax
    InvalidMethod(String),
    /// Invalid URL format
    InvalidUrl(String),
    /// Invalid header format
    InvalidHeader(String),
    /// Missing required request body
    MissingBody(String),
    /// General syntax error
    InvalidSyntax(String),
    /// Cursor position not on a valid request
    CursorNotOnRequest(usize),
}

impl fmt::Display for RequestParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RequestParseError::InvalidMethod(method) => {
                write!(f, "Invalid HTTP method: '{}'", method)
            }
            RequestParseError::InvalidUrl(url) => {
                write!(f, "Invalid URL format: '{}'", url)
            }
            RequestParseError::InvalidHeader(header) => {
                write!(f, "Invalid header format: '{}'", header)
            }
            RequestParseError::MissingBody(reason) => {
                write!(f, "Missing request body: {}", reason)
            }
            RequestParseError::InvalidSyntax(details) => {
                write!(f, "Invalid request syntax: {}", details)
            }
            RequestParseError::CursorNotOnRequest(line) => {
                write!(f, "Cursor not on a valid HTTP request (line {})", line)
            }
        }
    }
}

impl std::error::Error for RequestParseError {}

/// Represents errors that can occur during HTTP request execution
#[derive(Debug, Clone, PartialEq)]
pub enum ExecutionError {
    /// HTTP method is not supported by the native engine
    UnsupportedMethod(String),
    /// External HTTP tool not installed
    ToolNotInstalled(String),
    /// External tool execution failed
    ToolExecutionFailed(String),
    /// Network connection error
    NetworkError(String),
    /// Request timed out after specified milliseconds
    TimeoutError(u64),
    /// Could not parse tool output
    InvalidResponseFormat(String),
    /// Authentication/authorization failed
    AuthorizationError(String),
}

impl fmt::Display for ExecutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExecutionError::UnsupportedMethod(method) => {
                write!(
                    f,
                    "HTTP method '{}' is not supported by the native execution engine",
                    method
                )
            }
            ExecutionError::ToolNotInstalled(tool) => {
                write!(
                    f,
                    "External HTTP tool '{}' is not installed or not in PATH",
                    tool
                )
            }
            ExecutionError::ToolExecutionFailed(reason) => {
                write!(f, "External tool execution failed: {}", reason)
            }
            ExecutionError::NetworkError(details) => {
                write!(f, "Network error: {}", details)
            }
            ExecutionError::TimeoutError(duration_ms) => {
                write!(f, "Request timed out after {}ms", duration_ms)
            }
            ExecutionError::InvalidResponseFormat(reason) => {
                write!(f, "Could not parse tool response: {}", reason)
            }
            ExecutionError::AuthorizationError(details) => {
                write!(f, "Authorization failed: {}", details)
            }
        }
    }
}

impl std::error::Error for ExecutionError {}
