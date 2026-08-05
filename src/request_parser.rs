//! HTTP request parser module
//!
//! This module provides types and parsing logic for HTTP request blocks from `.http`/`.rest` files.
//! It handles request parsing, cursor-to-request mapping, and validation.

use crate::error_handler::RequestParseError;
use std::collections::HashMap;

/// Represents HTTP methods supported by the extension
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpMethod {
    GET,
    POST,
    PUT,
    DELETE,
    PATCH,
    HEAD,
    OPTIONS,
    Custom(String),
}

impl HttpMethod {
    /// Parse HTTP method from string
    pub fn parse(method: &str) -> Option<Self> {
        match method.to_uppercase().as_str() {
            "GET" => Some(HttpMethod::GET),
            "POST" => Some(HttpMethod::POST),
            "PUT" => Some(HttpMethod::PUT),
            "DELETE" => Some(HttpMethod::DELETE),
            "PATCH" => Some(HttpMethod::PATCH),
            "HEAD" => Some(HttpMethod::HEAD),
            "OPTIONS" => Some(HttpMethod::OPTIONS),
            _ => None, // Invalid methods return None, not Custom
        }
    }
}

impl std::fmt::Display for HttpMethod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HttpMethod::GET => write!(f, "GET"),
            HttpMethod::POST => write!(f, "POST"),
            HttpMethod::PUT => write!(f, "PUT"),
            HttpMethod::DELETE => write!(f, "DELETE"),
            HttpMethod::PATCH => write!(f, "PATCH"),
            HttpMethod::HEAD => write!(f, "HEAD"),
            HttpMethod::OPTIONS => write!(f, "OPTIONS"),
            HttpMethod::Custom(method) => write!(f, "{}", method),
        }
    }
}

/// Represents a cursor position in the editor
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorPosition {
    /// Line number (0-indexed)
    pub line: usize,
    /// Column number (0-indexed)
    pub column: usize,
}

impl CursorPosition {
    /// Create a new cursor position
    pub fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

/// Represents a parsed HTTP request block from a `.http` or `.rest` file
#[derive(Debug, Clone)]
pub struct HttpRequest {
    /// HTTP method (GET, POST, PUT, DELETE, PATCH, etc.)
    pub method: HttpMethod,
    /// Complete request URL or path
    pub url: String,
    /// HTTP version (default: "HTTP/1.1")
    pub http_version: String,
    /// Request headers
    pub headers: HashMap<String, String>,
    /// Request body content
    pub body: Option<String>,
    /// Start and end line numbers in the source file
    pub line_range: (usize, usize),
    /// Optional request name from `@name` annotation
    pub name: Option<String>,
    /// Variables defined in the request block
    pub variables: HashMap<String, String>,
    /// Stable index assigned after parsing (0-based, assigned by parse_file())
    pub file_number: usize,
    /// Ordered `@name = response.body.path` capture declarations (T030).
    ///
    /// Populated from declaration lines that precede (or trail) the request
    /// in its block, in source order. Paths are the dotted/`[n]` segments
    /// after `response.body.`.
    captures: Vec<crate::variables::response_store::CaptureDef>,
    /// Optional auth directive from an `@auth` line (US5 / FR-008).
    ///
    /// `@auth none` maps to `Some(AuthDirective::None)` so an explicit "none"
    /// is distinguished from "no directive declared at all".
    auth: Option<crate::variables::auth::AuthDirective>,
    /// Optional advanced-auth configuration from `@auth digest`, `@cert`,
    /// `@cert-pass`, `@aws-sign-v4` or `@azure-ad` directives (Feature 005).
    ///
    /// Mutual with `auth`: at most one provider per request block, and the last
    /// `@`-auth directive wins (contracts/auth.providers.md).
    auth_config: Option<crate::auth::config::AuthConfig>,
}

/// Builder for constructing HttpRequest instances
pub struct HttpRequestBuilder {
    method: Option<HttpMethod>,
    url: Option<String>,
    http_version: Option<String>,
    headers: HashMap<String, String>,
    body: Option<String>,
    line_range: Option<(usize, usize)>,
    name: Option<String>,
    variables: HashMap<String, String>,
    file_number: Option<usize>,
    captures: Vec<crate::variables::response_store::CaptureDef>,
    auth: Option<crate::variables::auth::AuthDirective>,
    auth_config: Option<crate::auth::config::AuthConfig>,
}

impl HttpRequestBuilder {
    /// Create a new HttpRequest builder
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            method: None,
            url: None,
            http_version: Some("HTTP/1.1".to_string()),
            headers: HashMap::new(),
            body: None,
            line_range: None,
            name: None,
            variables: HashMap::new(),
            file_number: None,
            captures: Vec::new(),
            auth: None,
            auth_config: None,
        }
    }

    /// Set the HTTP method
    pub fn method(mut self, method: HttpMethod) -> Self {
        self.method = Some(method);
        self
    }

    /// Set the request URL
    pub fn url(mut self, url: String) -> Self {
        self.url = Some(url);
        self
    }

    /// Set the HTTP version
    pub fn http_version(mut self, version: String) -> Self {
        self.http_version = Some(version);
        self
    }

    /// Set the request headers
    pub fn headers(mut self, headers: HashMap<String, String>) -> Self {
        self.headers = headers;
        self
    }

    /// Set the request body
    pub fn body(mut self, body: Option<String>) -> Self {
        self.body = body;
        self
    }

    /// Set the line range
    pub fn line_range(mut self, range: (usize, usize)) -> Self {
        self.line_range = Some(range);
        self
    }

    /// Set the request name
    pub fn name(mut self, name: Option<String>) -> Self {
        self.name = name;
        self
    }

    /// Set the file number
    pub fn file_number(mut self, num: usize) -> Self {
        self.file_number = Some(num);
        self
    }

    /// Build the HttpRequest
    pub fn build(self) -> HttpRequest {
        HttpRequest {
            method: self.method.unwrap_or(HttpMethod::GET),
            url: self.url.unwrap_or_default(),
            http_version: self.http_version.unwrap_or_else(|| "HTTP/1.1".to_string()),
            headers: self.headers,
            body: self.body,
            line_range: self.line_range.unwrap_or((0, 0)),
            name: self.name,
            variables: self.variables,
            file_number: self.file_number.unwrap_or(0),
            captures: self.captures,
            auth: self.auth,
            auth_config: self.auth_config,
        }
    }

    /// Register capture declarations for the request (T030).
    pub fn captures(mut self, captures: Vec<crate::variables::response_store::CaptureDef>) -> Self {
        self.captures = captures;
        self
    }

    /// Set the auth directive parsed from an `@auth` line (US5).
    pub fn auth(mut self, auth: Option<crate::variables::auth::AuthDirective>) -> Self {
        self.auth = auth;
        self
    }

    /// Set the advanced-auth configuration parsed from Feature 005 directives.
    pub fn auth_config(mut self, auth_config: Option<crate::auth::config::AuthConfig>) -> Self {
        self.auth_config = auth_config;
        self
    }
}

impl HttpRequest {
    /// Create a new builder for constructing an HttpRequest
    pub fn builder() -> HttpRequestBuilder {
        HttpRequestBuilder::new()
    }

    /// Validate that the URL is properly formatted
    pub fn is_valid_url(&self) -> bool {
        // Basic URL validation - checks for common patterns
        let url_lower = self.url.to_lowercase();
        url_lower.starts_with("http://") || url_lower.starts_with("https://")
    }

    /// Validate that the request has required body for methods that need it
    pub fn has_required_body(&self) -> bool {
        match self.method {
            HttpMethod::POST | HttpMethod::PUT | HttpMethod::PATCH => self.body.is_some(),
            _ => true,
        }
    }

    /// Ordered `@name = response.body.path` capture declarations (US4).
    pub fn capture_defs(&self) -> &[crate::variables::response_store::CaptureDef] {
        &self.captures
    }

    /// Optional auth directive parsed from an `@auth` line (US5).
    pub fn auth_directive(&self) -> Option<&crate::variables::auth::AuthDirective> {
        self.auth.as_ref()
    }

    /// Optional advanced-auth configuration (Feature 005).
    pub fn auth_config(&self) -> Option<&crate::auth::config::AuthConfig> {
        self.auth_config.as_ref()
    }
}

/// Represents the context of the file being edited
#[derive(Debug, Clone)]
pub struct FileContext {
    /// Absolute path to the file
    pub path: String,
    /// Complete file content
    pub content: String,
    /// File language/extension (http, rest, etc.)
    pub language: String,
    /// All parsed requests in the file (ordered by file_number)
    pub requests: Vec<HttpRequest>,
    /// Maps separator line numbers to the file_number of the request that follows
    pub separator_indexes: HashMap<usize, usize>,
}

impl FileContext {
    /// Create a new file context from pre-parsed requests
    pub fn new(
        path: String,
        content: String,
        language: String,
        mut requests: Vec<HttpRequest>,
    ) -> Self {
        requests.sort_by_key(|r| r.line_range.0);
        Self {
            path,
            content,
            language,
            requests,
            separator_indexes: HashMap::new(),
        }
    }

    /// Parse entire file content into individual request blocks
    /// Split at `###` delimiters, parse each block, assign sequential file_numbers
    pub fn parse_file(content: &str) -> Vec<HttpRequest> {
        let separators = Self::find_separators(content);
        let lines: Vec<&str> = content.lines().collect();

        let mut block_starts: Vec<usize> = vec![0];
        block_starts.extend(separators.iter().map(|&s| s + 1));

        let mut requests: Vec<HttpRequest> = Vec::new();

        for (i, &start) in block_starts.iter().enumerate() {
            let end = separators.get(i).copied().unwrap_or(lines.len());
            if start >= end || start >= lines.len() {
                continue;
            }

            let block_lines: Vec<&str> = lines[start..end].to_vec();
            let first_non_empty = block_lines.iter().position(|l| !l.trim().is_empty());
            if first_non_empty.is_none() {
                continue;
            }
            let trimmed_block: Vec<&str> = block_lines[first_non_empty.unwrap()..].to_vec();

            match Self::parse_request_block(&trimmed_block, start + first_non_empty.unwrap()) {
                Ok(mut request) => {
                    request.file_number = requests.len();
                    requests.push(request);
                }
                Err(e) => {
                    eprintln!("Warning: skipping malformed request block: {}", e);
                }
            }
        }

        requests
    }

    /// Create a new FileContext by auto-parsing content
    pub fn from_content(path: String, content: String, language: String) -> Self {
        let requests = Self::parse_file(&content);
        let separators = Self::find_separators(&content);
        let mut separator_indexes = HashMap::new();
        for &sep_line in &separators {
            if let Some(req) = requests.iter().find(|r| r.line_range.0 > sep_line) {
                separator_indexes.insert(sep_line, req.file_number);
            }
        }
        Self {
            path,
            content,
            language,
            requests,
            separator_indexes,
        }
    }

    /// Returns the user-facing message when no requests are found in the file
    pub fn no_requests_message() -> &'static str {
        "No requests found in file."
    }

    /// Find a request by its stable file_number
    pub fn find_request_by_number(&self, file_number: usize) -> Option<&HttpRequest> {
        self.requests.get(file_number)
    }

    /// Find all request separator lines in the content
    pub fn find_separators(content: &str) -> Vec<usize> {
        content
            .lines()
            .enumerate()
            .filter(|(_, line)| line.trim().starts_with("###"))
            .map(|(index, _)| index)
            .collect()
    }

    /// Find the request that contains the cursor position
    pub fn find_request_at_cursor(&self, cursor: CursorPosition) -> Option<&HttpRequest> {
        self.requests.iter().find(|request| {
            cursor.line >= request.line_range.0 && cursor.line <= request.line_range.1
        })
    }

    /// Find the nearest request to the cursor position
    pub fn find_nearest_request(&self, cursor: CursorPosition) -> Option<&HttpRequest> {
        let mut nearest: Option<&HttpRequest> = None;
        let mut nearest_distance = usize::MAX;

        for request in &self.requests {
            // Calculate distance to the start of the request
            let distance = cursor.line.abs_diff(request.line_range.0);

            if distance < nearest_distance {
                nearest_distance = distance;
                nearest = Some(request);
            }
        }

        nearest
    }

    /// Parse an `@name = response.body.path` declaration line into a capture definition (US4).
    ///
    /// Returns `None` for lines that do not follow the declaration grammar:
    /// `${trimmed}` already stripped of leading `@`. Only `response.body.*`
    /// sources are accepted in this release; other sources are ignored.
    fn parse_declaration_line(
        trimmed: &str,
    ) -> Option<crate::variables::response_store::CaptureDef> {
        let body = &trimmed[1..];
        let (name, rhs) = body.split_once('=')?;
        let name = name.trim();
        let rhs = rhs.trim();
        if name.is_empty() {
            return None;
        }
        let source = rhs.strip_prefix("response.body.")?;
        if source.is_empty() {
            return None;
        }
        Some(crate::variables::response_store::CaptureDef {
            name: name.to_string(),
            path: source.to_string(),
        })
    }

    /// Parse an `@auth` line into an [`AuthDirective`] (US5 / FR-008).
    ///
    /// Grammar: `@auth basic <username> <password>`, `@auth bearer <token>`,
    /// `@auth none`. Anything else yields `None` (the line passes through and
    /// is later dropped as a non-header directive). Values retain any
    /// `{{variable}}` references for resolution at dispatch time.
    fn parse_auth_line(trimmed: &str) -> Option<crate::variables::auth::AuthDirective> {
        // `@auth digest` is handled by the advanced-directive parser; leave the
        // `auth` field untouched so at most one provider is registered per block.
        if digest_directive(trimmed) {
            return None;
        }
        parse_auth_directive(trimmed)
    }

    /// Parse an `@cert`, `@cert-pass`, `@aws-sign-v4` or `@azure-ad` line into
    /// an [`AuthConfig`] (Feature 005).
    ///
    /// Returns `None` for lines that do not follow an advanced-auth grammar.
    /// Only `@auth digest` among the `@auth` schemes is advanced; it carries no
    /// arguments and reads credentials from variables at execution time.
    fn parse_advanced_auth_line(trimmed: &str) -> Option<crate::auth::config::AuthConfig> {
        let body = trimmed[1..].trim_start();
        let mut parts = body.split_whitespace();
        let kind = parts.next()?;
        if kind.eq_ignore_ascii_case("auth") {
            let scheme = parts.next()?.to_ascii_lowercase();
            if scheme == "digest" {
                if parts.next().is_some() {
                    return None;
                }
                return Some(crate::auth::config::AuthConfig::Digest {
                    username: "{{username}}".to_string(),
                    password: "{{password}}".to_string(),
                });
            }
            return None;
        }
        match kind.to_ascii_lowercase().as_str() {
            "cert" => {
                let path = parts.next()?;
                if parts.next().is_some() {
                    return None;
                }
                Some(crate::auth::config::AuthConfig::ClientCert {
                    path: Some(path.to_string()),
                    cert_pass: None,
                })
            }
            "cert-pass" => {
                let cert_pass = parts.next()?;
                if parts.next().is_some() {
                    return None;
                }
                Some(crate::auth::config::AuthConfig::ClientCert {
                    path: None,
                    cert_pass: Some(cert_pass.to_string()),
                })
            }
            "aws-sign-v4" => {
                let region = parts.next()?;
                let service = parts.next()?;
                let profile = parts.next();
                if parts.next().is_some() {
                    return None;
                }
                Some(crate::auth::config::AuthConfig::AwsSigV4 {
                    region: region.to_string(),
                    service: service.to_string(),
                    profile: profile.map(|p| p.to_string()),
                })
            }
            "azure-ad" => {
                let tenant = parts.next()?;
                let client_id = parts.next()?;
                let client_secret = parts.next()?;
                let scope = parts.next();
                if parts.next().is_some() {
                    return None;
                }
                Some(crate::auth::config::AuthConfig::AzureAd {
                    tenant: tenant.to_string(),
                    client_id: client_id.to_string(),
                    client_secret: client_secret.to_string(),
                    scope: scope.map(|s| s.to_string()),
                })
            }
            _ => None,
        }
    }
}

/// True when `trimmed` is an `@auth digest` line (zero args).
fn digest_directive(trimmed: &str) -> bool {
    let body = trimmed[1..].trim_start();
    let mut parts = body.split_whitespace();
    if !parts.next().is_some_and(|k| k.eq_ignore_ascii_case("auth")) {
        return false;
    }
    matches!(parts.next(), Some(s) if s.eq_ignore_ascii_case("digest"))
}

/// Wrapped form of the legacy inline [`parse_auth_line`] body.
fn parse_auth_directive(trimmed: &str) -> Option<crate::variables::auth::AuthDirective> {
    let body = trimmed[1..].trim_start();
    let mut parts = body.split_whitespace();
    let kind = parts.next()?;
    if !kind.eq_ignore_ascii_case("auth") {
        return None;
    }
    let scheme = parts.next()?.to_ascii_lowercase();
    match scheme.as_str() {
        "none" => {
            if parts.next().is_some() {
                return None;
            }
            Some(crate::variables::auth::AuthDirective::None)
        }
        "basic" => {
            let username = parts.next()?;
            let password = parts.next()?;
            if parts.next().is_some() {
                return None;
            }
            Some(crate::variables::auth::AuthDirective::Basic {
                username: username.to_string(),
                password: password.to_string(),
            })
        }
        "bearer" => {
            let token = parts.next()?;
            if parts.next().is_some() {
                return None;
            }
            Some(crate::variables::auth::AuthDirective::Bearer {
                token: token.to_string(),
            })
        }
        _ => None,
    }
}

impl FileContext {
    /// Parse a request from a single line
    pub fn parse_request_from_line(
        line: &str,
        line_number: usize,
    ) -> Result<HttpRequest, RequestParseError> {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return Err(RequestParseError::InvalidSyntax("Empty line".to_string()));
        }

        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() < 2 {
            return Err(RequestParseError::InvalidSyntax(
                "Request line must contain at least method and URL".to_string(),
            ));
        }

        let method = HttpMethod::parse(parts[0])
            .ok_or_else(|| RequestParseError::InvalidMethod(parts[0].to_string()))?;
        let url = parts[1].to_string();
        let http_version = if parts.len() > 2 {
            parts[2].to_string()
        } else {
            "HTTP/1.1".to_string()
        };

        Ok(HttpRequest::builder()
            .method(method)
            .url(url)
            .http_version(http_version)
            .line_range((line_number, line_number))
            .build())
    }

    /// Parse a complete request block from multiple lines
    pub fn parse_request_block(
        lines: &[&str],
        start_line: usize,
    ) -> Result<HttpRequest, RequestParseError> {
        if lines.is_empty() {
            return Err(RequestParseError::InvalidSyntax(
                "Empty request block".to_string(),
            ));
        }

        // First pass: strip declaration lines so they never leak into headers
        // or body content. `@name = response.body.path` becomes a capture;
        // `@auth basic …` / `@auth bearer …` / `@auth none` becomes the request's
        // auth directive; `@auth digest`, `@cert`, `@cert-pass`, `@aws-sign-v4`
        // and `@azure-ad` become the request's advanced auth configuration.
        // Lines may precede the request line, sit among headers, or trail the
        // body (quickstart scenarios 7, 10). Non-matching `@...` lines pass
        // through untouched. Track each surviving line's original index so
        // reported line numbers stay correct.
        let mut captures: Vec<crate::variables::response_store::CaptureDef> = Vec::new();
        let mut auth: Option<crate::variables::auth::AuthDirective> = None;
        let mut auth_config: Option<crate::auth::config::AuthConfig> = None;
        let mut content: Vec<(usize, &str)> = Vec::new();
        for (idx, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with('@') {
                if let Some(def) = Self::parse_declaration_line(trimmed) {
                    captures.push(def);
                    continue;
                }
                if let Some(config) = Self::parse_advanced_auth_line(trimmed) {
                    auth_config = Some(config);
                    auth = None;
                    continue;
                }
                if let Some(directive) = Self::parse_auth_line(trimmed) {
                    auth = Some(directive);
                    auth_config = None;
                    continue;
                }
            }
            content.push((idx, line));
        }

        if content.is_empty() {
            return Err(RequestParseError::InvalidSyntax(
                "Empty request block".to_string(),
            ));
        }

        // Parse the request line at its original position in the block
        let request_line = start_line + content[0].0;
        let mut request = Self::parse_request_from_line(content[0].1, request_line)?;

        let mut headers: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        let mut body_lines: Vec<String> = Vec::new();
        let mut in_body = false;
        let mut body_start = start_line;

        // Parse headers and body, tracking original line numbers
        for (_i, (orig_idx, line)) in content.iter().enumerate().skip(1) {
            let line_number = start_line + orig_idx;
            let trimmed = line.trim();

            // Check for blank line separating headers from body
            if trimmed.is_empty() {
                in_body = true;
                body_start = line_number + 1;
                continue;
            }

            if in_body {
                body_lines.push(line.to_string());
            } else if trimmed.contains(':') {
                // Parse header
                let parts: Vec<&str> = trimmed.splitn(2, ':').collect();
                if parts.len() == 2 {
                    let name = parts[0].trim().to_string();
                    let value = parts[1].trim().to_string();
                    headers.insert(name, value);
                }
            }
        }

        // Update request with parsed headers, captures, auth and body
        request.auth = auth;
        request.auth_config = auth_config;
        request.captures = captures;
        request.headers = headers;
        request.body = if body_lines.is_empty() {
            None
        } else {
            Some(body_lines.join("\n"))
        };

        // Update line range to include the entire request block. Computed from
        // the original (un-stripped) `lines` so stripping `@` declarations does
        // not shrink the reported range.
        let end_line = if body_lines.is_empty() {
            start_line + lines.len() - 1
        } else {
            body_start + body_lines.len() - 1
        };
        request.line_range = (start_line, end_line);

        Ok(request)
    }
}
