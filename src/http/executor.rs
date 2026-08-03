//! Native request execution engine.
//!
//! Executes a domain [`HttpRequest`] through Zed's host-mediated
//! `http_client::fetch()` and adapts the result back into our [`HttpResponse`].
//! Synchronous from the extension's perspective — the Zed host performs the
//! actual network I/O (see `research.md`).

use crate::http::client::NativeHttpRequest;
use crate::http::error::classify;
use crate::panel::renderer::HttpResponseBodyKind;
use crate::response_formatter::HttpResponseBuilder;
use crate::{ExecutionError, HttpResponse};

/// Execute a [`NativeHttpRequest`] through Zed's host-mediated `fetch()`.
///
/// Synchronous from the extension's perspective; the Zed host performs the
/// network I/O and applies redirect/compression policies. Telemetry
/// (`execution_time_ms`, `request_id`) is passed by the caller.
///
/// [`RequestExecution::execute`] currently calls the limited variant directly;
/// this unbounded convenience wrapper is retained as the public contract entry
/// point on the exported crate API.
#[allow(dead_code)]
pub fn execute_native(
    request: NativeHttpRequest,
    execution_time_ms: u64,
    request_id: String,
) -> Result<HttpResponse, ExecutionError> {
    let body_limit = usize::MAX; // truncation is applied at render time
    execute_native_limited(request, execution_time_ms, request_id, body_limit)
}

/// Execute a [`NativeHttpRequest`], truncating the retained body to
/// `body_limit` bytes so callers (panel/save) bound memory on huge responses.
///
/// Because the host `http-response` carries no status code in 0.1.0, the
/// response is reported nominally as `200 OK`; callers that need real status
/// are expected to tunnel it through headers until the host API exposes it.
pub fn execute_native_limited(
    request: NativeHttpRequest,
    execution_time_ms: u64,
    request_id: String,
    body_limit: usize,
) -> Result<HttpResponse, ExecutionError> {
    let zed_request = request.into_zed_request()?;

    let http_response =
        zed_extension_api::http_client::fetch(&zed_request).map_err(|raw| classify(&raw))?;

    let headers = http_response.headers;
    let engine_response = build_engine_response(headers, http_response.body, body_limit);

    Ok(engine_response.into_http_response(execution_time_ms, request_id))
}

/// Build an [`EngineResponse`] from host-returned headers and body bytes.
///
/// Pure and deterministic: no host I/O, so it can be exercised directly by unit
/// tests (the network boundary lives entirely in [`execute_native_limited`]).
pub fn build_engine_response(
    headers: Vec<(String, String)>,
    body_bytes: Vec<u8>,
    body_limit: usize,
) -> EngineResponse {
    let content_type = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
        .map(|(_, value)| value.clone());

    let mut body_bytes = body_bytes;
    let truncated = body_bytes.len() > body_limit;
    if truncated {
        body_bytes.truncate(body_limit);
    }

    EngineResponse {
        status_code: 200,
        status_text: "OK".to_string(),
        headers,
        body_bytes,
        body_kind: content_type_to_kind(content_type.as_deref()),
        truncated,
    }
}

/// Response body bytes carried across the host boundary, with kind + truncation.
///
/// Kept small so callers (panel, save) can re-render without re-reading the host.
pub struct EngineResponse {
    /// Nominal HTTP status code (best-effort; host 0.1.0 doesn't expose it).
    pub status_code: u16,
    /// Nominal status text.
    pub status_text: String,
    /// Response headers.
    pub headers: Vec<(String, String)>,
    /// Raw response body bytes.
    pub body_bytes: Vec<u8>,
    /// Classified body kind.
    pub body_kind: HttpResponseBodyKind,
    /// Whether the body was truncated to `max_body_bytes`.
    pub truncated: bool,
}

/// Resolve a request's Content-Type (if any) to a [`HttpResponseBodyKind`].
///
/// Parameters (`; charset=...`) are stripped. Handles structured-suffix types
/// (`+json`, `+xml`). Missing or unknown types fall back to `Text`.
pub fn content_type_to_kind(content_type: Option<&str>) -> HttpResponseBodyKind {
    let essence = content_type
        .map(|c| c.split(';').next().unwrap_or("").trim().to_lowercase())
        .unwrap_or_default();

    if essence.ends_with("+json") || essence == "application/json" || essence == "text/json" {
        HttpResponseBodyKind::Json
    } else if essence.ends_with("+xml") || essence.ends_with("/xml") {
        HttpResponseBodyKind::Xml
    } else if essence == "text/html" || essence == "application/xhtml+xml" {
        HttpResponseBodyKind::Html
    } else {
        HttpResponseBodyKind::Text
    }
}

impl EngineResponse {
    /// Convert into a domain [`HttpResponse`] for the response viewer.
    pub fn into_http_response(self, execution_time_ms: u64, request_id: String) -> HttpResponse {
        HttpResponseBuilder::new()
            .status_code(self.status_code)
            .status_text(self.status_text)
            .headers(
                self.headers
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            )
            .body(String::from_utf8_lossy(&self.body_bytes).to_string())
            .body_kind(self.body_kind)
            .truncated(self.truncated)
            .execution_time_ms(execution_time_ms)
            .request_id(request_id)
            .build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_type_json_variants() {
        assert_eq!(
            content_type_to_kind(Some("application/json")),
            HttpResponseBodyKind::Json
        );
        assert_eq!(
            content_type_to_kind(Some(
                "application/problem+json; charset=utf-8; boundary=xyz"
            )),
            HttpResponseBodyKind::Json
        );
    }

    #[test]
    fn content_type_xml_and_html() {
        assert_eq!(
            content_type_to_kind(Some("application/xml")),
            HttpResponseBodyKind::Xml
        );
        assert_eq!(
            content_type_to_kind(Some("text/html")),
            HttpResponseBodyKind::Html
        );
        // +xhtml is XML per structured-suffix rule, not HTML, in this phase.
        assert_eq!(
            content_type_to_kind(Some("application/xhtml+xml")),
            HttpResponseBodyKind::Xml
        );
    }

    #[test]
    fn content_type_text_and_missing() {
        assert_eq!(
            content_type_to_kind(Some("text/plain")),
            HttpResponseBodyKind::Text
        );
        assert_eq!(
            content_type_to_kind(Some("image/png")),
            HttpResponseBodyKind::Text,
            "binary fallback is text placeholder this phase"
        );
        assert_eq!(content_type_to_kind(None), HttpResponseBodyKind::Text);
        assert_eq!(
            content_type_to_kind(Some("application/vnd.api+json")),
            HttpResponseBodyKind::Json
        );
        assert_eq!(
            content_type_to_kind(Some("text/html; charset=utf-8")),
            HttpResponseBodyKind::Html
        );
    }

    #[test]
    fn build_engine_response_detects_content_type_case_insensitively() {
        let headers = vec![
            ("content-type".to_string(), "Application/JSON".to_string()),
            ("X-Rate-Limit".to_string(), "42".to_string()),
        ];
        let resp = build_engine_response(headers.clone(), b"{\"a\":1}".to_vec(), usize::MAX);
        assert_eq!(resp.status_code, 200);
        assert_eq!(resp.status_text, "OK");
        assert_eq!(resp.headers, headers);
        assert_eq!(resp.body_kind, HttpResponseBodyKind::Json);
        assert!(!resp.truncated);
        assert_eq!(resp.body_bytes, b"{\"a\":1}".to_vec());
    }

    #[test]
    fn build_engine_response_truncates_oversized_body() {
        let resp = build_engine_response(vec![], b"0123456789abcdef".to_vec(), 8);
        assert!(resp.truncated);
        assert_eq!(resp.body_bytes, b"01234567".to_vec());

        let exact = build_engine_response(vec![], b"01234567".to_vec(), 8);
        assert!(!exact.truncated);
        assert_eq!(exact.body_bytes, b"01234567".to_vec());
    }

    #[test]
    fn into_http_response_maps_everything() {
        let resp = EngineResponse {
            status_code: 200,
            status_text: "OK".to_string(),
            headers: vec![("Content-Type".to_string(), "text/plain".to_string())],
            body_bytes: b"hello \xff world".to_vec(),
            body_kind: HttpResponseBodyKind::Text,
            truncated: true,
        };
        let http = resp.into_http_response(12, "3:1".to_string());
        assert_eq!(http.status_code, 200);
        assert_eq!(http.status_text, "OK");
        assert_eq!(http.execution_time_ms, 12);
        assert_eq!(http.request_id, "3:1");
        assert!(http.truncated);
        assert!(http.body.contains("hello"));
        let ct = http.headers.get("Content-Type").map(|v| v.as_str());
        assert_eq!(ct, Some("text/plain"));
    }
}
