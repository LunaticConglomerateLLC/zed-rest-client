//! Native HTTP client conversion layer.
//!
//! Maps our domain request ([`HttpRequest`]) onto Zed's host-mediated
//! `http_client::HttpRequest` (see `contracts/http-engine.md`). No network I/O
//! happens here — this module only bridges representation.

use crate::{ExecutionError, HttpMethod, HttpRequest};
use zed_extension_api::http_client::{HttpMethod as ZedMethod, HttpRequestBuilder};

/// A request prepared for the Zed host HTTP stack.
///
/// Mirrors [`HttpRequest`] with host-native fields. Constructed `TryFrom` the
/// domain request so unsupported methods surface as
/// [`ExecutionError::UnsupportedMethod`] rather than panicking.
#[derive(Debug, Clone)]
pub struct NativeHttpRequest {
    /// HTTP method.
    pub method: ZedMethod,
    /// Full request URL.
    pub url: String,
    /// Request headers (host representation in insertion-preserving order).
    pub headers: Vec<(String, String)>,
    /// Request body, if any.
    pub body: Option<Vec<u8>>,
    /// Whether the request should follow redirects (used to set redirect policy).
    pub follow_redirects: bool,
    /// Client identity for mutual TLS, if a certificate identity has been
    /// configured (Feature 005, US2).
    ///
    /// This is a **dormant attach seam** (T009 / research.md decision 3): the
    /// host `http-request` surface in `zed_extension_api` 0.1.0 exposes no TLS
    /// configuration (`{ method, url, headers, body, redirect-policy }`), so
    /// this field is intentionally not plumbed into `HttpRequestBuilder` yet.
    /// It is reserved so that `@cert` / `@cert-pass` already produce a loaded,
    /// validated identity that attaches the moment the host exposes a TLS API.
    pub tls_client_identity: Option<crate::auth::client_cert::ClientIdentity>,
}

impl TryFrom<&HttpRequest> for NativeHttpRequest {
    type Error = ExecutionError;

    fn try_from(request: &HttpRequest) -> Result<Self, Self::Error> {
        let method = match request.method {
            HttpMethod::GET => ZedMethod::Get,
            HttpMethod::POST => ZedMethod::Post,
            HttpMethod::PUT => ZedMethod::Put,
            HttpMethod::DELETE => ZedMethod::Delete,
            HttpMethod::PATCH => ZedMethod::Patch,
            HttpMethod::HEAD => ZedMethod::Head,
            HttpMethod::OPTIONS => ZedMethod::Options,
            HttpMethod::Custom(ref custom) => {
                return Err(ExecutionError::UnsupportedMethod(custom.clone()))
            }
        };

        let headers = request
            .headers
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();

        let body = request.body.clone().map(|b| b.into_bytes());

        Ok(Self {
            method,
            url: request.url.clone(),
            headers,
            body,
            follow_redirects: true,
            tls_client_identity: None,
        })
    }
}

impl NativeHttpRequest {
    /// Convert into a Zed `http_client::HttpRequest`, ready for `fetch()`.
    ///
    /// Errors are strings on the host side; we surface them as
    /// [`ExecutionError::InvalidResponseFormat`] since the request builder only
    /// fails when the required fields are absent (guaranteed by our invariant).
    pub fn into_zed_request(
        self,
    ) -> Result<zed_extension_api::http_client::HttpRequest, ExecutionError> {
        let mut builder = HttpRequestBuilder::new()
            .method(self.method)
            .url(self.url)
            .headers(self.headers);

        if let Some(body) = self.body {
            builder = builder.body(body);
        }

        builder
            .redirect_policy(if self.follow_redirects {
                zed_extension_api::http_client::RedirectPolicy::FollowLimit(5)
            } else {
                zed_extension_api::http_client::RedirectPolicy::NoFollow
            })
            .build()
            .map_err(ExecutionError::InvalidResponseFormat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request_parser::HttpRequestBuilder;

    #[test]
    fn maps_supported_methods_to_zed_methods() {
        use zed_extension_api::http_client::HttpMethod::*;
        let cases = [
            (HttpMethod::GET, Get),
            (HttpMethod::POST, Post),
            (HttpMethod::PUT, Put),
            (HttpMethod::DELETE, Delete),
            (HttpMethod::PATCH, Patch),
            (HttpMethod::HEAD, Head),
            (HttpMethod::OPTIONS, Options),
        ];
        for (domain, expected) in cases {
            let req = HttpRequestBuilder::new()
                .method(domain)
                .url("https://example.com".to_string())
                .build();
            let native = NativeHttpRequest::try_from(&req).unwrap();
            assert_eq!(native.method, expected);
        }
    }

    #[test]
    fn custom_method_errors_as_unsupported() {
        let req = HttpRequestBuilder::new()
            .method(HttpMethod::Custom("PROPPATCH".to_string()))
            .url("https://example.com".to_string())
            .build();
        match NativeHttpRequest::try_from(&req) {
            Err(ExecutionError::UnsupportedMethod(m)) => assert_eq!(m, "PROPPATCH"),
            other => panic!("expected UnsupportedMethod, got {:?}", other),
        }
    }

    #[test]
    fn preserves_headers_and_body() {
        let mut headers = std::collections::HashMap::new();
        headers.insert("content-type".to_string(), "application/json".to_string());
        let req = HttpRequestBuilder::new()
            .method(HttpMethod::POST)
            .url("https://example.com".to_string())
            .headers(headers)
            .body(Some("{\"a\":1}".to_string()))
            .build();
        let native = NativeHttpRequest::try_from(&req).unwrap();
        assert_eq!(
            native.headers,
            vec![("content-type".to_string(), "application/json".to_string())]
        );
        assert_eq!(native.body, Some(br#"{"a":1}"#.to_vec()));
        assert!(native.follow_redirects);
    }

    #[test]
    fn html_body_requests_appear_with_scheme_in_url() {
        let req = HttpRequestBuilder::new()
            .method(HttpMethod::GET)
            .url("http://example.com".to_string())
            .build();
        let native = NativeHttpRequest::try_from(&req).unwrap();
        assert_eq!(native.url, "http://example.com");
    }

    #[test]
    fn into_zed_request_builds_valid_host_request() {
        let req = HttpRequestBuilder::new()
            .method(HttpMethod::GET)
            .url("https://example.com".to_string())
            .build();
        let native = NativeHttpRequest::try_from(&req).unwrap();
        // A valid request must convert without error into the host representation.
        assert!(native.into_zed_request().is_ok());
    }

    #[test]
    fn no_follow_requests_use_no_follow_redirect_policy() {
        let native = NativeHttpRequest {
            method: ZedMethod::Get,
            url: "https://example.com".to_string(),
            headers: vec![],
            body: None,
            follow_redirects: false,
            tls_client_identity: None,
        };
        let converted = native.into_zed_request().unwrap();
        match converted.redirect_policy {
            zed_extension_api::http_client::RedirectPolicy::NoFollow => {}
            other => panic!("expected NoFollow policy, got {:?}", other),
        }
    }

    #[test]
    fn follow_redirects_uses_bounded_follow_policy() {
        let native = NativeHttpRequest {
            method: ZedMethod::Get,
            url: "https://example.com".to_string(),
            headers: vec![],
            body: Some(b"payload".to_vec()),
            follow_redirects: true,
            tls_client_identity: None,
        };
        let converted = native.into_zed_request().unwrap();
        match converted.redirect_policy {
            zed_extension_api::http_client::RedirectPolicy::FollowLimit(5) => {}
            other => panic!("expected FollowLimit(5) policy, got {:?}", other),
        }
    }
}
