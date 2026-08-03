//! Executor module
//!
//! This module handles HTTP request execution. The default path is the native
//! engine backed by `zed_extension_api::http_client::fetch()` (see `http/`);
//! a CLI fallback exists behind a config flag.

use crate::http::executor::execute_native_limited;
use crate::variables::auth::build_authorization_header;
use crate::variables::resolver::{
    resolve, ResolutionEntry, ResolutionReport, ResolutionScopes, VariableKind,
};
use crate::{ExecutionError, ExecutionStatus, HttpRequest, HttpResponse, NativeHttpRequest};
use std::collections::HashMap;

/// Resolve all resolvable parts of a request — URL, header values and body —
/// against the given scopes, returning the resolved request plus the merged
/// per-variable report.
///
/// The request is never dispatched when `report.failed()` (see
/// `request_execution_blocks_on_failed_resolution`).
pub fn resolve_request(
    request: &HttpRequest,
    scopes: &ResolutionScopes<'_>,
) -> (HttpRequest, ResolutionReport) {
    let mut resolved = request.clone();
    let mut entries = Vec::new();
    let mut failed = false;

    let url_result = resolve(&request.url, scopes);
    resolved.url = url_result.text;
    entries.extend(url_result.report.entries);
    failed |= url_result.report.failed;

    // Auth directive wins over any user-written `Authorization` header
    // (data-model §8 / contracts/auth.md); credentials still go through the
    // variable resolver first so an undefined credential blocks execution
    // with a clear entry in the report. The resolver closure passed to
    // `build_authorization_header` must stay `Fn`, so credentials are resolved
    // here (mutating the report freely) and the header is then built from the
    // already-resolved directive.
    let mut auth_header: Option<(String, String)> = None;
    if let Some(directive) = request.auth_directive() {
        let mut resolve_value = |raw: &str| {
            let result = resolve(raw, scopes);
            entries.extend(result.report.entries);
            failed |= result.report.failed;
            if result.report.failed {
                None
            } else {
                Some(result.text)
            }
        };
        let resolved_directive: Option<crate::variables::auth::AuthDirective> = match directive {
            crate::variables::auth::AuthDirective::Basic { username, password } => {
                match (resolve_value(username), resolve_value(password)) {
                    (Some(username), Some(password)) => {
                        Some(crate::variables::auth::AuthDirective::Basic { username, password })
                    }
                    _ => None,
                }
            }
            crate::variables::auth::AuthDirective::Bearer { token } => resolve_value(token)
                .map(|token| crate::variables::auth::AuthDirective::Bearer { token }),
            crate::variables::auth::AuthDirective::None => {
                Some(crate::variables::auth::AuthDirective::None)
            }
        };
        if let Some(resolved) = resolved_directive {
            match build_authorization_header(&resolved, |v| Some(v.to_string())) {
                Ok(Some((name, value))) => {
                    auth_header = Some((name, value));
                }
                Ok(None) => {}
                Err(e) => {
                    entries.push(ResolutionEntry::new_failed(
                        "auth".to_string(),
                        VariableKind::Environment,
                        Some(e.to_string()),
                    ));
                    failed = true;
                }
            }
        }
    }

    let mut headers: HashMap<String, String> = HashMap::new();
    if let Some((name, value)) = auth_header {
        let _ = headers.insert(name, value);
    }
    for (key, value) in &request.headers {
        let result = resolve(value, scopes);
        headers.insert(key.clone(), result.text);
        entries.extend(result.report.entries);
        failed |= result.report.failed;
    }
    resolved.headers = headers;

    if let Some(body) = &request.body {
        let result = resolve(body, scopes);
        resolved.body = Some(result.text);
        entries.extend(result.report.entries);
        failed |= result.report.failed;
    }

    (resolved, ResolutionReport { entries, failed })
}

/// Map the first failed resolution entry to a blocking [`ExecutionError`].
///
/// Dynamic failures surface as `InvalidDynamicArgs`; circular references as
/// `VariableCycle`; everything else (including depth exhaustion and plain
/// undefined variables) as `UndefinedVariable`.
fn blocking_error(report: &ResolutionReport) -> Option<ExecutionError> {
    let entry = report.first_failure()?;
    match entry.kind {
        VariableKind::Dynamic => Some(ExecutionError::InvalidDynamicArgs(
            entry.reason.clone().unwrap_or_default(),
        )),
        _ => {
            let reason = entry.reason.as_deref().unwrap_or_default();
            if reason.contains("Circular") {
                Some(ExecutionError::VariableCycle(entry.name.clone()))
            } else {
                Some(ExecutionError::UndefinedVariable(entry.name.clone()))
            }
        }
    }
}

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
    /// Resolution report from the variables pass (T022); retained so the
    /// slash-command layer can render it on failure.
    pub resolution_report: Option<ResolutionReport>,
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
            resolution_report: None,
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
    pub fn execute(
        &mut self,
        execution_mode: &str,
        body_limit: usize,
        resolution_scopes: Option<&ResolutionScopes<'_>>,
    ) -> Result<(), ExecutionError> {
        // Mark as in progress
        self.status = ExecutionStatus::InProgress;
        self.start_time = Some(chrono::Utc::now().timestamp());

        // Resolve `{{ ... }}` placeholders across URL, headers and body before
        // any conversion or dispatch (FR-005 / SC-003). When any variable fails
        // to resolve, the request is blocked — never dispatched. The report is
        // retained (T022) so callers can render it.
        if let Some(scopes) = resolution_scopes {
            let (resolved_request, report) = resolve_request(&self.request, scopes);
            self.resolution_report = Some(report.clone());
            if let Some(err) = blocking_error(&report) {
                return self.fail(err);
            }
            self.request = resolved_request;
        }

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
