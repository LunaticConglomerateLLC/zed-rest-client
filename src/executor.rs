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

/// The HTTP method name for RFC 7616 (the Zed host enum has no `as_str`).
fn method_str(method: &zed_extension_api::http_client::HttpMethod) -> &'static str {
    use zed_extension_api::http_client::HttpMethod as M;
    match method {
        M::Get => "GET",
        M::Head => "HEAD",
        M::Post => "POST",
        M::Put => "PUT",
        M::Delete => "DELETE",
        M::Options => "OPTIONS",
        M::Patch => "PATCH",
    }
}

/// The RFC 7616 request-target: the URL path (plus optional query), without
/// scheme/host/credentials.
fn request_uri(url: &str) -> String {
    let without_scheme = match url.find("://") {
        Some(idx) => &url[idx + 3..],
        None => url,
    };
    let path_start = without_scheme.find('/').unwrap_or(without_scheme.len());
    let path = &without_scheme[path_start..];
    if path.is_empty() {
        "/".to_string()
    } else {
        path.to_string()
    }
}

/// Resolve the inline AWS credentials already substituted into the resolved
/// request's `{{aws_access_key_id}}`-style variables (FR-007 source #1).
///
/// Values are read from the resolved request's explicit header lines (after the
/// resolver ran), mirroring the executor's other credential flows; absent
/// values fall back to the rest of the chain.
fn inline_aws_credentials(
    request: &HttpRequest,
) -> Option<crate::auth::aws_credentials::InlineAwsCredentials> {
    use crate::auth::aws_credentials::InlineAwsCredentials;

    let header = |name: &str| {
        request
            .headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    };
    let access_key_id = header("aws-access-key-id")?;
    let secret_access_key = header("aws-secret-access-key")?;
    // Session token is optional; a missing token falls back to the chain.
    if access_key_id.is_empty() || secret_access_key.is_empty() {
        return None;
    }
    Some(InlineAwsCredentials {
        access_key_id: access_key_id.to_string(),
        secret_access_key: secret_access_key.to_string(),
        session_token: header("aws-session-token").map(ToOwned::to_owned),
    })
}

/// Locate the home directory from the process environment (`HOME` on unix,
/// `USERPROFILE` on Windows). The shared credentials file lives under it.
fn home_dir() -> Option<String> {
    std::env::var("HOME")
        .ok()
        .or_else(|| std::env::var("USERPROFILE").ok())
}

/// Extract a `Digest` challenge value from response headers, if present.
///
/// The host exposes no status code, so presence of a `WWW-Authenticate` header
/// naming the Digest scheme is the interception signal (research.md #1).
fn digest_challenge(headers: &HashMap<String, String>) -> Option<String> {
    let value = headers.iter().find_map(|(name, value)| {
        if name.eq_ignore_ascii_case("WWW-Authenticate") {
            Some(value.as_str())
        } else {
            None
        }
    })?;
    let trimmed = value.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("digest") {
        Some(trimmed["Digest".len()..].trim_start().to_string())
    } else {
        None
    }
}

/// Strip any existing `Authorization` header and set the fresh digest value.
fn replace_authorization(native_request: &mut NativeHttpRequest, value: &str) {
    native_request
        .headers
        .retain(|(name, _)| !name.eq_ignore_ascii_case("authorization"));
    native_request
        .headers
        .push(("Authorization".to_string(), value.to_string()));
}

/// Whether a `Digest` challenge carries `stale=true` (case-insensitive value,
/// per RFC 7616 §2.4 / §3.3).
fn digest_is_stale(challenge: &str) -> bool {
    crate::auth::digest::challenge_param(challenge, "stale")
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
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
    /// Shared Azure AD token cache (T029), attached by the slash-command layer
    /// so tokens survive across requests for the extension session.
    pub azure_token_cache:
        Option<std::sync::Arc<std::sync::Mutex<crate::auth::azure_ad::AzureTokenCache>>>,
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
            azure_token_cache: None,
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

        let mut native_request = match NativeHttpRequest::try_from(&self.request) {
            Ok(request) => request,
            Err(e) => return self.fail(e),
        };

        if execution_mode.eq_ignore_ascii_case("cli") {
            // Legacy CLI path retained for future wiring; not delegated here.
            return self.fail(ExecutionError::ToolNotInstalled("httpYac".to_string()));
        }

        // Feature 005: an advanced auth config decorates the request before
        // dispatch (contracts/auth.providers.md). Digest and friends signal
        // `ChallengeAwaited` so the executor performs the 401 interception /
        // retry handshake; the concrete provider is built from the RESOLVED
        // config (FR-011 — `{{username}}`/`{{password}}` are already substituted).
        let mut provider = self.build_auth_provider()?;

        let started = chrono::Utc::now();
        let execution_time_ms = started.timestamp_millis();
        let request_id = format!("{}:{}", self.request.file_number, self.request.line_range.0);

        // Ready providers decorate the request once and dispatch.
        let prep = match &mut provider {
            Some(p) => match p.prepare(&mut native_request) {
                Ok(prep) => prep,
                Err(e) => return self.fail(e),
            },
            None => crate::auth::AuthPreparation::Ready,
        };

        let http_response = match prep {
            crate::auth::AuthPreparation::Ready => {
                match execute_native_limited(
                    native_request,
                    execution_time_ms as u64,
                    request_id,
                    body_limit,
                ) {
                    Ok(response) => response,
                    Err(e) => return self.fail(e),
                }
            }
            crate::auth::AuthPreparation::ChallengeAwaited => {
                match self.digest_handshake(
                    provider,
                    &mut native_request,
                    execution_time_ms as u64,
                    &request_id,
                    body_limit,
                ) {
                    Ok(response) => response,
                    Err(e) => return self.fail(e),
                }
            }
        };

        let mut response = http_response;
        let ended = chrono::Utc::now();
        response.execution_time_ms = (ended.timestamp_millis() - started.timestamp_millis()) as u64;

        self.response = Some(response);
        self.status = ExecutionStatus::Completed;
        self.end_time = Some(ended.timestamp());

        Ok(())
    }

    /// Construct the concrete [`AuthProvider`] for the request's advanced auth
    /// config, if any. Credentials arrive already resolved from the variable
    /// engine (`auth_config` holds final values after `resolve_request`).
    /// Client-cert config validation (e.g. `@cert-pass` without `@cert`) also
    /// surfaces here as [`ExecutionError::InvalidAuthDirective`].
    fn build_auth_provider(
        &self,
    ) -> Result<Option<Box<dyn crate::auth::AuthProvider>>, ExecutionError> {
        use crate::auth::{config::AuthConfig, AuthProvider};

        let Some(config) = self.request.auth_config().cloned() else {
            return Ok(None);
        };

        let provider: Box<dyn AuthProvider> = match config {
            AuthConfig::Digest { username, password } => {
                Box::new(crate::auth::DigestAuthProvider::new(username, password))
            }
            AuthConfig::ClientCert { path: None, .. } => {
                return Err(ExecutionError::InvalidAuthDirective(
                    "@cert-pass requires an @cert directive.".to_string(),
                ))
            }
            // Cert loader (T017) validates & loads the identity; attach happens
            // via the dormant seam once the host exposes a TLS API.
            AuthConfig::ClientCert { path: Some(_), .. } => {
                Box::new(crate::auth::ClientCertAuthProvider::from_config(&config))
            }
            AuthConfig::AwsSigV4 {
                region,
                service,
                profile,
            } => {
                // Inline AWS credentials arrive already resolved from the
                // variable engine (`{{aws_access_key_id}}`-style). They win the
                // fixed chain (FR-007).
                let inline = inline_aws_credentials(&self.request);
                let credentials = crate::auth::aws_credentials::resolve_credentials(
                    inline,
                    Some(region.clone()),
                    service.clone(),
                    profile.clone(),
                    &|key| std::env::var(key).ok(),
                    home_dir().as_deref(),
                )?;
                let native_for_signing = NativeHttpRequest::try_from(&self.request)?;
                Box::new(crate::auth::aws_sigv4::AwsSigV4AuthProvider::new(
                    credentials,
                    &native_for_signing,
                    None,
                ))
            }
            AuthConfig::AzureAd {
                tenant,
                client_id,
                client_secret,
                scope,
            } => {
                // Shared in-memory cache (extension session lifecycle). A
                // fallback cache is created when the caller did not supply one
                // (e.g. unit tests), so the provider is always safe to build.
                let cache = match &self.azure_token_cache {
                    Some(cache) => cache.clone(),
                    None => std::sync::Arc::new(std::sync::Mutex::new(
                        crate::auth::azure_ad::AzureTokenCache::new(),
                    )),
                };
                Box::new(crate::auth::azure_ad::AzureAdAuthProvider::new(
                    tenant,
                    client_id,
                    client_secret,
                    scope,
                    cache,
                ))
            }
        };

        Ok(Some(provider))
    }

    /// Execute the digest 401-interception handshake: dispatch the raw request,
    /// observe a `WWW-Authenticate: Digest` challenge, compute the RFC 7616
    /// header, and re-dispatch exactly once. A residual challenge or a malformed
    /// challenge surfaces as [`ExecutionError::DigestAuthFailed`].
    ///
    /// The host `http-response` exposes no status code in 0.1.0, so the challenge
    /// is detected via the response *headers* (research.md #1).
    #[allow(clippy::too_many_arguments)]
    fn digest_handshake(
        &self,
        mut provider: Option<Box<dyn crate::auth::AuthProvider>>,
        native_request: &mut NativeHttpRequest,
        execution_time_ms: u64,
        request_id: &str,
        body_limit: usize,
    ) -> Result<HttpResponse, ExecutionError> {
        let method = method_str(&native_request.method);
        let uri = request_uri(&self.request.url);
        let uri = uri.as_str();

        // First dispatch: unauthenticated.
        let first = execute_native_limited(
            native_request.clone(),
            execution_time_ms,
            request_id.to_string(),
            body_limit,
        )?;

        // Only Digest providers can consume a challenge; anything else that
        // claimed ChallengeAwaited is a contract violation we surface plainly.
        let Some(provider) = provider.as_mut() else {
            return Ok(first);
        };

        let Some(challenge) = digest_challenge(&first.headers) else {
            return Ok(first);
        };

        let header_value = match provider.handle_challenge(&challenge, method, uri) {
            Ok(Some(value)) => value,
            Ok(None) => return Ok(first),
            Err(e) => return Err(e),
        };

        // Re-prepare: strip any stale Authorization, then re-dispatch once.
        replace_authorization(native_request, &header_value);

        let second = execute_native_limited(
            native_request.clone(),
            execution_time_ms,
            request_id.to_string(),
            body_limit,
        )?;

        // A residual `WWW-Authenticate: Digest` may carry `stale=true` on the
        // SAME nonce (RFC 7616 §3.3): the server wants a re-request with a
        // fresh cnonce and the next `nc` value (contracts/digest.md + data-model
        // "Digest nc lifecycle"). Re-challenge exactly once; a *new* nonce is
        // still handled — the provider resets its counter — but a second
        // residual challenge means authentication genuinely failed.
        if let Some(second_challenge) = digest_challenge(&second.headers) {
            if digest_is_stale(&second_challenge) {
                let header_value = match provider.handle_challenge(&second_challenge, method, uri) {
                    Ok(Some(value)) => value,
                    Ok(None) => return Ok(second),
                    Err(e) => return Err(e),
                };
                replace_authorization(native_request, &header_value);

                let third = execute_native_limited(
                    native_request.clone(),
                    execution_time_ms,
                    request_id.to_string(),
                    body_limit,
                )?;

                if digest_challenge(&third.headers).is_some() {
                    return Err(ExecutionError::DigestAuthFailed(
                        "Digest authentication failed after retry: server re-issued a stale nonce challenge."
                            .to_string(),
                    ));
                }
                return Ok(third);
            }
            return Err(ExecutionError::DigestAuthFailed(
                "Digest authentication failed after retry: server re-issued a challenge."
                    .to_string(),
            ));
        }

        Ok(second)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::config::AuthConfig;
    use crate::variables::auth::AuthDirective;
    use crate::variables::resolver::{ResolutionEntry, ResolutionReport};

    fn exec_with_auth_config(config: AuthConfig) -> RequestExecution {
        let request = HttpRequest::builder()
            .method(crate::HttpMethod::GET)
            .url("https://example.com/".to_string())
            .auth_config(Some(config))
            .build();
        RequestExecution::new(request)
    }

    #[test]
    fn method_str_maps_every_http_method() {
        use zed_extension_api::http_client::HttpMethod as M;
        assert_eq!(method_str(&M::Get), "GET");
        assert_eq!(method_str(&M::Head), "HEAD");
        assert_eq!(method_str(&M::Post), "POST");
        assert_eq!(method_str(&M::Put), "PUT");
        assert_eq!(method_str(&M::Delete), "DELETE");
        assert_eq!(method_str(&M::Options), "OPTIONS");
        assert_eq!(method_str(&M::Patch), "PATCH");
    }

    #[test]
    fn request_uri_extracts_path_keeps_query_and_defaults_to_slash() {
        assert_eq!(
            request_uri("https://example.com/dir/index.html"),
            "/dir/index.html"
        );
        assert_eq!(
            request_uri("https://example.com/dir/page?q=1&r=2"),
            "/dir/page?q=1&r=2"
        );
        assert_eq!(request_uri("https://example.com"), "/");
        assert_eq!(request_uri("example.com/noscheme"), "/noscheme");
    }

    #[test]
    fn digest_challenge_extracts_value_only_for_digest_scheme() {
        let mut headers = HashMap::new();
        headers.insert(
            "WWW-Authenticate".to_string(),
            "Digest realm=\"x\", nonce=\"n\"".to_string(),
        );
        assert_eq!(
            digest_challenge(&headers).as_deref(),
            Some("realm=\"x\", nonce=\"n\"")
        );
        headers.insert(
            "WWW-Authenticate".to_string(),
            "Basic realm=\"x\"".to_string(),
        );
        assert_eq!(digest_challenge(&headers), None);
        headers.clear();
        headers.insert("Content-Type".to_string(), "text/plain".to_string());
        assert_eq!(digest_challenge(&headers), None);
    }

    #[test]
    fn inline_aws_credentials_reads_resolved_headers() {
        let mut request = HttpRequest::builder()
            .method(crate::HttpMethod::GET)
            .url("https://example.com/".to_string())
            .build();
        let mut headers = HashMap::new();
        headers.insert("aws-access-key-id".to_string(), "AKIDEXAMPLE".to_string());
        headers.insert(
            "aws-secret-access-key".to_string(),
            "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".to_string(),
        );
        headers.insert("aws-session-token".to_string(), "session-tok".to_string());
        request.headers = headers;
        let creds = inline_aws_credentials(&request).expect("inline creds present");
        assert_eq!(creds.access_key_id, "AKIDEXAMPLE");
        assert_eq!(
            creds.secret_access_key,
            "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY"
        );
        assert_eq!(creds.session_token.as_deref(), Some("session-tok"));
    }

    #[test]
    fn inline_aws_credentials_none_when_partial_or_empty() {
        let mut request = HttpRequest::builder()
            .method(crate::HttpMethod::GET)
            .url("https://example.com/".to_string())
            .build();
        assert_eq!(inline_aws_credentials(&request), None);
        let mut headers = HashMap::new();
        headers.insert("aws-access-key-id".to_string(), "AKIDEXAMPLE".to_string());
        request.headers = headers.clone();
        assert_eq!(inline_aws_credentials(&request), None);
        request.headers = headers.clone();
        let entry = request
            .headers
            .get_mut("aws-access-key-id")
            .expect("key present");
        *entry = String::new();
        assert_eq!(inline_aws_credentials(&request), None);
    }

    #[test]
    fn home_dir_prefers_home_over_userprofile() {
        let previous_home = std::env::var("HOME").ok();
        std::env::set_var("HOME", "/tmp/fake-home");
        std::env::set_var("USERPROFILE", "/tmp/fake-userprofile");
        assert_eq!(home_dir().as_deref(), Some("/tmp/fake-home"));
        if let Some(previous) = previous_home {
            std::env::set_var("HOME", previous);
        } else {
            std::env::remove_var("HOME");
        }
        std::env::remove_var("USERPROFILE");
    }

    #[test]
    fn blocking_error_maps_dynamic_and_circular_and_undefined() {
        let dynamic_report = ResolutionReport {
            entries: vec![ResolutionEntry::new_failed(
                "t".to_string(),
                VariableKind::Dynamic,
                Some("bad args".to_string()),
            )],
            failed: true,
        };
        assert!(matches!(
            blocking_error(&dynamic_report),
            Some(ExecutionError::InvalidDynamicArgs(_))
        ));

        let circular_report = ResolutionReport {
            entries: vec![ResolutionEntry::new_failed(
                "a".to_string(),
                VariableKind::Environment,
                Some("Circular variable reference...".to_string()),
            )],
            failed: true,
        };
        assert!(matches!(
            blocking_error(&circular_report),
            Some(ExecutionError::VariableCycle(name)) if name == "a"
        ));

        let undefined_report = ResolutionReport {
            entries: vec![ResolutionEntry::new_failed(
                "missing".to_string(),
                VariableKind::Environment,
                Some("undefined".to_string()),
            )],
            failed: true,
        };
        assert!(matches!(
            blocking_error(&undefined_report),
            Some(ExecutionError::UndefinedVariable(name)) if name == "missing"
        ));

        assert_eq!(
            blocking_error(&ResolutionReport {
                entries: vec![],
                failed: false
            }),
            None
        );
    }

    #[test]
    fn build_auth_provider_rejects_cert_pass_without_cert() {
        let exec = exec_with_auth_config(AuthConfig::ClientCert {
            path: None,
            cert_pass: Some("sekret".to_string()),
        });
        match exec.build_auth_provider() {
            Err(ExecutionError::InvalidAuthDirective(msg)) => {
                assert!(
                    msg.contains("@cert-pass requires an @cert directive"),
                    "{msg}"
                )
            }
            other => panic!("expected InvalidAuthDirective, got {:?}", other.err()),
        }
    }

    #[test]
    fn build_auth_provider_builds_digest_provider() {
        let exec = exec_with_auth_config(AuthConfig::Digest {
            username: "a".to_string(),
            password: "b".to_string(),
        });
        let provider = exec.build_auth_provider().expect("provider builds");
        assert_eq!(
            provider
                .as_ref()
                .map(|p| p.scheme_name().to_string())
                .as_deref(),
            Some("digest")
        );
    }

    #[test]
    fn build_auth_provider_builds_aws_provider_from_inline_creds() {
        let mut request = HttpRequest::builder()
            .method(crate::HttpMethod::GET)
            .url("https://example.com/".to_string())
            .auth_config(Some(AuthConfig::AwsSigV4 {
                region: "us-east-1".to_string(),
                service: "s3".to_string(),
                profile: None,
            }))
            .build();
        let mut headers = HashMap::new();
        headers.insert("aws-access-key-id".to_string(), "AKIDEXAMPLE".to_string());
        headers.insert(
            "aws-secret-access-key".to_string(),
            "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".to_string(),
        );
        request.headers = headers;
        let exec = RequestExecution::new(request);
        let provider = exec
            .build_auth_provider()
            .expect("inline credentials win the chain — no fs read");
        assert_eq!(
            provider
                .as_ref()
                .map(|p| p.scheme_name().to_string())
                .as_deref(),
            Some("aws-sign-v4")
        );
    }

    #[test]
    fn build_auth_provider_builds_azure_provider_with_fresh_cache() {
        let exec = exec_with_auth_config(AuthConfig::AzureAd {
            tenant: "contoso.onmicrosoft.com".to_string(),
            client_id: "cid".to_string(),
            client_secret: "cs".to_string(),
            scope: None,
        });
        let provider = exec.build_auth_provider().expect("provider builds");
        assert_eq!(
            provider
                .as_ref()
                .map(|p| p.scheme_name().to_string())
                .as_deref(),
            Some("azure-ad")
        );
    }

    #[test]
    fn build_auth_provider_none_without_config() {
        let exec = RequestExecution::new(
            HttpRequest::builder()
                .method(crate::HttpMethod::GET)
                .url("https://example.com/".to_string())
                .build(),
        );
        assert!(exec.build_auth_provider().unwrap().is_none());
    }

    #[test]
    fn digest_directive_prepare_returns_challenge_awaited() {
        let provider = crate::auth::DigestAuthProvider::new("a".to_string(), "b".to_string());
        let mut native = NativeHttpRequest::try_from(
            &HttpRequest::builder()
                .method(crate::HttpMethod::GET)
                .url("https://example.com/".to_string())
                .build(),
        )
        .expect("converts");
        assert!(matches!(
            crate::auth::AuthProvider::prepare(&provider, &mut native),
            Ok(crate::auth::AuthPreparation::ChallengeAwaited)
        ));
    }

    #[test]
    fn replace_authorization_replaces_case_insensitively() {
        let mut native = NativeHttpRequest {
            method: zed_extension_api::http_client::HttpMethod::Get,
            url: "https://example.com/".to_string(),
            headers: vec![
                ("Authorization".to_string(), "Bearer old".to_string()),
                ("content-type".to_string(), "text/plain".to_string()),
            ],
            body: None,
            follow_redirects: true,
            tls_client_identity: None,
        };
        replace_authorization(&mut native, "Digest nc=00000001");
        assert_eq!(native.headers.len(), 2);
        assert_eq!(
            native
                .headers
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case("authorization"))
                .unwrap()
                .1,
            "Digest nc=00000001"
        );
    }

    #[test]
    fn digest_is_stale_detects_true_and_ignores_others() {
        assert!(digest_is_stale(
            "Digest realm=\"t\", nonce=\"n\", stale=true, qop=\"auth\""
        ));
        assert!(digest_is_stale("stale=TRUE"));
        assert!(!digest_is_stale(
            "Digest realm=\"t\", nonce=\"n\", stale=false"
        ));
        assert!(!digest_is_stale("Digest realm=\"t\", nonce=\"n\""));
        assert!(!digest_is_stale("not a digest challenge"));
    }

    #[test]
    fn digest_provider_exposes_current_nonce_and_nc() {
        let mut provider = crate::auth::DigestAuthProvider::new("a".to_string(), "b".to_string());
        assert_eq!(provider.current_nonce(), None);
        assert_eq!(provider.current_nc(), 0);
        provider
            .handle_challenge_with_cnonce(
                "Digest realm=\"t\", qop=\"auth\", nonce=\"n1\"",
                "GET",
                "/",
                "c1",
            )
            .expect("challenge handled");
        assert_eq!(provider.current_nonce(), Some("n1"));
        assert_eq!(provider.current_nc(), 1);
        provider
            .handle_challenge_with_cnonce(
                "Digest realm=\"t\", qop=\"auth\", nonce=\"n1\", stale=true",
                "GET",
                "/",
                "c2",
            )
            .expect("stale re-challenge handled");
        assert_eq!(provider.current_nonce(), Some("n1"));
        assert_eq!(provider.current_nc(), 2, "same nonce keeps counting");
    }

    #[test]
    fn directive_provider_handle_challenge_defaults_to_none() {
        let mut provider =
            crate::auth::DirectiveAuthProvider::from_directive(AuthDirective::Bearer {
                token: "t".to_string(),
            });
        assert_eq!(
            crate::auth::AuthProvider::handle_challenge(&mut provider, "anything", "GET", "/"),
            Ok(None)
        );
    }
}
