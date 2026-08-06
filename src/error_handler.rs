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
    /// A `{{variable}}` referenced in a request is not defined in any scope
    UndefinedVariable(String),
    /// Two or more `{{variables}}` reference each other cyclically
    VariableCycle(String),
    /// The environment file (or active environment selection) is invalid
    InvalidEnvironmentFile(String),
    /// A `response.body.path` capture path did not match the response body
    ExtractionFailure(String),
    /// A `$dynamic` generator invocation had wrong arguments
    InvalidDynamicArgs(String),
    /// An `@auth` directive was malformed or unsupported
    InvalidAuthDirective(String),
    /// The server issued a Digest challenge the client cannot satisfy
    UnsupportedDigestChallenge(String),
    /// Digest authentication failed during challenge/response
    DigestAuthFailed(String),
    /// A client certificate could not be loaded or does not apply
    ClientCertError(String),
    /// No AWS credentials could be resolved from any source
    AwsCredentialError(String),
    /// An Azure AD token request failed or was rejected
    TokenFetchError(String),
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
            ExecutionError::UndefinedVariable(name) => {
                write!(
                    f,
                    "Variable \"{{{{{}}}}}\" is not defined in current environment.",
                    name
                )
            }
            ExecutionError::VariableCycle(name) => {
                write!(
                    f,
                    "Circular variable reference involving \"{{{{{}}}}}\".",
                    name
                )
            }
            ExecutionError::InvalidEnvironmentFile(reason) => {
                write!(f, "Invalid environment file: {}.", reason)
            }
            ExecutionError::ExtractionFailure(path) => {
                write!(f, "Not a valid JSON value at path \"{}\".", path)
            }
            ExecutionError::InvalidDynamicArgs(message) => {
                write!(f, "{}", message)
            }
            ExecutionError::InvalidAuthDirective(reason) => {
                write!(f, "Invalid @auth directive: {}.", reason)
            }
            ExecutionError::UnsupportedDigestChallenge(reason) => {
                write!(f, "Unsupported digest challenge: {}.", reason)
            }
            ExecutionError::DigestAuthFailed(reason) => {
                write!(f, "Digest authentication failed: {}", reason)
            }
            ExecutionError::ClientCertError(reason) => {
                write!(f, "Client certificate error: {}", reason)
            }
            ExecutionError::AwsCredentialError(reason) => {
                write!(f, "AWS credential error: {}", reason)
            }
            ExecutionError::TokenFetchError(reason) => {
                write!(f, "Azure AD token error: {}", reason)
            }
        }
    }
}

impl std::error::Error for ExecutionError {}
