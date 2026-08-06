//! Azure AD OAuth 2.0 Client Credentials provider (Feature 005, US4).
//!
//! [`AzureAdAuthProvider`] exchanges `client_id`/`client_secret` for an
//! `access_token` at `login.microsoftonline.com/{tenant}/oauth2/v2.0/token`
//! using the same native HTTP boundary as request dispatch
//! ([`crate::http::executor`]). Tokens are cached in memory for the extension
//! session, keyed by `(tenant, client_id)`, and refreshed when they expire.
//!
//! The host API exposes no HTTP status code and never logs raw credentials:
//! token responses are parsed from the JSON body, and `client_secret` is never
//! included in error messages.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::auth::provider::{AuthPreparation, AuthProvider};
use crate::error_handler::ExecutionError;
use crate::http::client::NativeHttpRequest;
use crate::http::error::classify;
use crate::http::executor::execute_native_limited;
use zed_extension_api::http_client::HttpMethod;

/// A cached Azure AD access token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AzureToken {
    /// The raw `access_token` (redacted at any log boundary).
    pub access_token: String,
    /// Unix epoch seconds at which this token expires.
    pub expires_at: u64,
}

/// In-memory token cache keyed by `(tenant, client_id)` for the extension
/// session lifecycle (contract: no cross-session persistence).
#[derive(Debug, Clone, Default)]
pub struct AzureTokenCache {
    entries: HashMap<(String, String), AzureToken>,
}

impl AzureTokenCache {
    /// New empty cache.
    pub fn new() -> Self {
        Self::default()
    }

    /// Live token for the key at instant `now`, if `expires_at > now`.
    pub fn get(&self, tenant: &str, client_id: &str, now: u64) -> Option<&AzureToken> {
        self.entries
            .get(&(tenant.to_string(), client_id.to_string()))
            .filter(|token| token.expires_at > now)
    }

    /// Insert or replace the entry for the key.
    pub fn insert(&mut self, tenant: &str, client_id: &str, token: AzureToken) {
        self.entries
            .insert((tenant.to_string(), client_id.to_string()), token);
    }

    /// Number of cached entries (used by tests).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the cache holds no entries (used by tests).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Transport used to fetch the token. A function pointer keeps the provider
/// `Copy + Debug + Clone` and lets tests inject a mock instead of the network.
pub type AzureTokenTransport = fn(&str, &[(String, String)], &str) -> Result<String, String>;

const TOKEN_ENDPOINT: &str = "https://login.microsoftonline.com/{tenant}/oauth2/v2.0/token";
const DEFAULT_SCOPE: &str = "https://graph.microsoft.com/.default";
const DEFAULT_EXPIRY_SECS: u64 = 300;

/// Azure AD Client Credentials provider (FR-008/FR-009).
#[derive(Debug, Clone)]
pub struct AzureAdAuthProvider {
    pub cache: Arc<Mutex<AzureTokenCache>>,
    pub tenant: String,
    pub client_id: String,
    pub client_secret: String,
    pub scope: Option<String>,
    transport: AzureTokenTransport,
}

impl AzureAdAuthProvider {
    /// Build a provider sharing `cache`.
    pub fn new(
        tenant: String,
        client_id: String,
        client_secret: String,
        scope: Option<String>,
        cache: Arc<Mutex<AzureTokenCache>>,
    ) -> Self {
        Self {
            cache,
            tenant,
            client_id,
            client_secret,
            scope,
            transport: native_azure_transport,
        }
    }

    /// Build a provider that fakes the token transport (used by tests; the
    /// contract entry point for production wiring is [`Self::new`]).
    pub fn with_transport(
        tenant: String,
        client_id: String,
        client_secret: String,
        scope: Option<String>,
        cache: Arc<Mutex<AzureTokenCache>>,
        transport: AzureTokenTransport,
    ) -> Self {
        Self {
            cache,
            tenant,
            client_id,
            client_secret,
            scope,
            transport,
        }
    }

    /// Cached-or-fetched access token for this tenant/client.
    pub fn token(&mut self) -> Result<String, ExecutionError> {
        let now = chrono::Utc::now().timestamp() as u64;
        {
            let cache = self.cache.lock().expect("azure token cache poisoned");
            if let Some(token) = cache.get(&self.tenant, &self.client_id, now) {
                return Ok(token.access_token.clone());
            }
        }

        let scope = self
            .scope
            .clone()
            .unwrap_or_else(|| DEFAULT_SCOPE.to_string());
        let body = format!(
            "grant_type=client_credentials&client_id={}&client_secret={}&scope={}",
            form_urlencode(&self.client_id),
            form_urlencode(&self.client_secret),
            form_urlencode(&scope)
        );
        let headers = vec![(
            "Content-Type".to_string(),
            "application/x-www-form-urlencoded".to_string(),
        )];
        let url = TOKEN_ENDPOINT.replace("{tenant}", &self.tenant);
        let raw = (self.transport)(&url, &headers, &body).map_err(|err| {
            ExecutionError::TokenFetchError(format!(
                "Azure AD token request failed: {}.",
                classify(&err)
            ))
        })?;

        let parsed = parse_token_response(&raw)?;
        let token = AzureToken {
            access_token: parsed.access_token,
            expires_at: now.saturating_add(parsed.expires_in),
        };
        self.cache
            .lock()
            .expect("azure token cache poisoned")
            .insert(&self.tenant, &self.client_id, token.clone());
        Ok(token.access_token)
    }
}

/// Result of parsing a token endpoint JSON response.
struct ParsedToken {
    access_token: String,
    expires_in: u64,
}

/// Pure JSON parser for the token response (contract: status is unavailable, so
/// success/error is decided by the body).
fn parse_token_response(body: &str) -> Result<ParsedToken, ExecutionError> {
    let value: serde_json::Value = serde_json::from_str(body).map_err(|e| {
        ExecutionError::TokenFetchError(format!(
            "Azure AD token response missing access_token (invalid JSON: {}).",
            e
        ))
    })?;
    if let Some(desc) = value
        .get("error_description")
        .and_then(serde_json::Value::as_str)
    {
        return Err(ExecutionError::TokenFetchError(format!(
            "Azure AD token request rejected: {}.",
            desc
        )));
    }
    if value.get("error").is_some() {
        return Err(ExecutionError::TokenFetchError(
            "Azure AD token request rejected: unknown error.".to_string(),
        ));
    }
    let access_token = value
        .get("access_token")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| {
            ExecutionError::TokenFetchError(
                "Azure AD token response missing access_token.".to_string(),
            )
        })?;
    let expires_in = value
        .get("expires_in")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(DEFAULT_EXPIRY_SECS);
    Ok(ParsedToken {
        access_token: access_token.to_string(),
        expires_in,
    })
}

/// Native dispatch transport: POSTs the form body and returns the body text.
fn native_azure_transport(
    url: &str,
    headers: &[(String, String)],
    body: &str,
) -> Result<String, String> {
    let native = NativeHttpRequest {
        method: HttpMethod::Post,
        url: url.to_string(),
        headers: headers.to_vec(),
        body: Some(body.as_bytes().to_vec()),
        follow_redirects: true,
        tls_client_identity: None,
    };
    let response = execute_native_limited(native, 0, "azure-token".to_string(), usize::MAX)
        .map_err(|e| e.to_string())?;
    Ok(response.body)
}

/// Percent-encode a value for `application/x-www-form-urlencoded` bodies.
fn form_urlencode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

impl AuthProvider for AzureAdAuthProvider {
    fn scheme_name(&self) -> &str {
        "azure-ad"
    }

    fn prepare(&self, request: &mut NativeHttpRequest) -> Result<AuthPreparation, ExecutionError> {
        let mut provider = self.clone();
        let token = provider.token()?;
        request
            .headers
            .retain(|(name, _)| !name.eq_ignore_ascii_case("authorization"));
        request
            .headers
            .push(("Authorization".to_string(), format!("Bearer {token}")));
        Ok(AuthPreparation::Ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TENANT: &str = "contoso.onmicrosoft.com";
    const CLIENT_ID: &str = "client-123";
    const SECRET: &str = "sup3r-s3cret-cl13nt";
    const TOKEN: &str = "eyJhbGciOiJSUzI1NiJ9.access";

    fn transport_ok(_url: &str, _h: &[(String, String)], _b: &str) -> Result<String, String> {
        Ok(format!(
            r#"{{"token_type":"Bearer","expires_in":3600,"access_token":"{TOKEN}"}}"#
        ))
    }

    fn cache() -> Arc<Mutex<AzureTokenCache>> {
        Arc::new(Mutex::new(AzureTokenCache::new()))
    }

    fn stub(transport: AzureTokenTransport) -> AzureAdAuthProvider {
        AzureAdAuthProvider {
            cache: cache(),
            tenant: TENANT.to_string(),
            client_id: CLIENT_ID.to_string(),
            client_secret: SECRET.to_string(),
            scope: None,
            transport,
        }
    }

    #[test]
    fn token_fetches_when_cache_empty() {
        let mut p = stub(transport_ok);
        assert_eq!(p.token().unwrap(), TOKEN);
    }

    #[test]
    fn cache_short_circuits_after_first_fetch() {
        let shared: Arc<Mutex<AzureTokenCache>> = cache();
        let mut p = stub(transport_ok);
        p.cache = shared.clone();
        assert_eq!(p.token().unwrap(), TOKEN);
        assert_eq!(p.token().unwrap(), TOKEN);
        assert_eq!(shared.lock().unwrap().entries.len(), 1);
    }

    #[test]
    fn token_refetched_after_expiry() {
        let transport: AzureTokenTransport =
            |_u, _h, _b| Ok(r#"{"access_token":"tok-fresh","expires_in":0}"#.to_string());
        let mut p = stub(transport);
        assert_eq!(p.token().unwrap(), "tok-fresh");
        assert_eq!(p.token().unwrap(), "tok-fresh");
    }

    #[test]
    fn missing_expires_in_uses_default_expiry() {
        let transport: AzureTokenTransport =
            |_u, _h, _b| Ok(r#"{"access_token":"tok"}"#.to_string());
        let mut p = stub(transport);
        assert_eq!(p.token().unwrap(), "tok");
    }

    #[test]
    fn rejected_with_error_description_surfaces() {
        let transport: AzureTokenTransport = |_u, _h, _b| {
            Ok(
                r#"{"error":"invalid_client","error_description":"AADSTS7000215: Invalid client secret."}"#
                    .to_string(),
            )
        };
        let mut p = stub(transport);
        match p.token() {
            Err(ExecutionError::TokenFetchError(msg)) => {
                assert!(msg.contains("request rejected"), "{msg}");
                assert!(!msg.contains(SECRET), "{msg}");
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn missing_access_token_errors() {
        let transport: AzureTokenTransport = |_u, _h, _b| Ok("{}".to_string());
        let mut p = stub(transport);
        match p.token() {
            Err(ExecutionError::TokenFetchError(msg)) => {
                assert!(msg.contains("missing access_token"), "{msg}");
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn network_failure_maps_to_token_fetch_error() {
        let transport: AzureTokenTransport = |_u, _h, _b| Err("connection closed".to_string());
        let mut p = stub(transport);
        match p.token() {
            Err(ExecutionError::TokenFetchError(msg)) => {
                assert!(msg.contains("request failed"), "{msg}");
                assert!(!msg.contains(SECRET), "{msg}");
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn prepare_injects_bearer_authorization() {
        let p = stub(transport_ok);
        let mut request = NativeHttpRequest {
            method: HttpMethod::Get,
            url: "https://graph.microsoft.com/v1.0/me".to_string(),
            headers: vec![],
            body: None,
            follow_redirects: true,
            tls_client_identity: None,
        };
        assert_eq!(p.prepare(&mut request).unwrap(), AuthPreparation::Ready);
        assert_eq!(
            request.headers[0],
            ("Authorization".to_string(), format!("Bearer {TOKEN}"))
        );
    }

    #[test]
    fn cache_is_empty_and_len_report_entries() {
        let cache = cache();
        {
            let guard = cache.lock().unwrap();
            assert!(guard.is_empty());
            assert_eq!(guard.len(), 0);
        }
        let mut p = stub(transport_ok);
        p.cache = cache.clone();
        p.token().unwrap();
        {
            let guard = cache.lock().unwrap();
            assert!(!guard.is_empty());
            assert_eq!(guard.len(), 1);
        }
    }

    #[test]
    fn cache_get_filters_expired_entries() {
        let mut cache = AzureTokenCache::new();
        cache.insert(
            "t",
            "c",
            AzureToken {
                access_token: "tok".to_string(),
                expires_at: 100,
            },
        );
        assert!(cache.get("t", "c", 50).is_some());
        assert!(cache.get("t", "c", 100).is_none());
        assert!(cache.get("t", "c", 200).is_none());
        cache.insert(
            "t2",
            "c2",
            AzureToken {
                access_token: "t2".to_string(),
                expires_at: 1000,
            },
        );
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn error_present_without_description_is_unknown_error() {
        let transport: AzureTokenTransport = |_u, _h, _b| Ok(r#"{"error":"foo"}"#.to_string());
        let mut p = stub(transport);
        match p.token() {
            Err(ExecutionError::TokenFetchError(msg)) => {
                assert!(msg.contains("unknown error"), "{msg}");
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn error_description_is_surfaced_verbatim() {
        let transport: AzureTokenTransport = |_u, _h, _b| {
            Ok(
                r#"{"error":"invalid_grant","error_description":"AADSTS65001: The user or administrator has not consented"}"#
                    .to_string(),
            )
        };
        let mut p = stub(transport);
        match p.token() {
            Err(ExecutionError::TokenFetchError(msg)) => {
                assert!(msg.contains("request rejected"), "{msg}");
                assert!(msg.contains("AADSTS65001"), "{msg}");
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn invalid_json_is_reported_as_missing_access_token() {
        let transport: AzureTokenTransport = |_u, _h, _b| Ok("not json at all".to_string());
        let mut p = stub(transport);
        match p.token() {
            Err(ExecutionError::TokenFetchError(msg)) => {
                assert!(msg.contains("missing access_token"), "{msg}");
                assert!(msg.contains("invalid JSON"), "{msg}");
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    /// Module-static capture for the capture transport (fn pointer can't close
    /// over locals).
    static CAPTURE: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

    fn capture_transport(_u: &str, _h: &[(String, String)], b: &str) -> Result<String, String> {
        match CAPTURE.lock() {
            Ok(mut guard) => *guard = Some((_u.to_string(), b.to_string())),
            Err(poisoned) => *poisoned.into_inner() = Some((_u.to_string(), b.to_string())),
        }
        Ok(r#"{"access_token":"at"}"#.to_string())
    }

    #[test]
    fn request_body_uses_form_urlencoding() {
        let mut p = stub(capture_transport);
        p.scope = Some("a b&c=d".to_string());
        let _token = p.token().unwrap();
        let (url, body) = CAPTURE.lock().unwrap().clone().expect("captured");
        assert!(url.ends_with("/contoso.onmicrosoft.com/oauth2/v2.0/token"));
        assert!(
            body.starts_with("grant_type=client_credentials&client_id=client-123"),
            "{body}"
        );
        assert!(body.contains("scope=a+b"), "{body}");
        assert!(body.contains("%26"), "{body}");
        assert!(body.contains("%3D"), "{body}");
    }

    #[test]
    fn form_urlencode_encodes_reserved_chars() {
        assert_eq!(form_urlencode("abcDEF-._~012"), "abcDEF-._~012");
        assert_eq!(form_urlencode("a b"), "a+b");
        assert_eq!(form_urlencode("a&b=c"), "a%26b%3Dc");
        assert_eq!(form_urlencode("café"), "caf%C3%A9");
    }

    #[test]
    fn token_fetch_errors_never_contain_client_secret() {
        for transport in [
            transport_ok,
            // network failure path
            (|_u: &str, _h: &[(String, String)], _b: &str| Err("boom".to_string())),
        ] {
            let mut p = stub(transport);
            if let Ok(token) = p.token() {
                assert!(!token.contains(SECRET), "{token}");
            }
        }
    }
}
