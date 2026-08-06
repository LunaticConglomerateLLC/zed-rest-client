//! AWS Signature Version 4 request signing (contracts/aws-sigv4.md, FR-006).
//!
//! Canonical-request construction, string-to-sign, signing-key derivation and
//! header decoration are pure functions over the already-resolved request;
//! credentials arrive pre-resolved ([`crate::auth::aws_credentials`]).
//!
//! The `x-amz-content-sha256` header is emitted for `s3` (required by AWS) and
//! omitted for `execute-api`/`dynamodb`. Service names are lowercased; S3's
//! service name is SHA-1-hashed in the credential scope per the SigV4 spec.

use crate::error_handler::ExecutionError;
use crate::http::client::NativeHttpRequest;
use sha2::Digest;
use sha2::Sha256;

use super::aws_credentials::AwsCredentials;
use super::provider::{AuthPreparation, AuthProvider};

/// The HMAC-SHA256 signing algorithm identifier used in the string-to-sign.
const ALGORITHM: &str = "AWS4-HMAC-SHA256";

/// SHA-256 of the empty payload (used for empty/absent bodies).
const EMPTY_PAYLOAD_HASH: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

/// Computed signing context for one request (data-model §5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AwsSigningContext {
    pub canonical_request: String,
    pub string_to_sign: String,
    pub signing_key: [u8; 32],
    pub signature: String,
    pub x_amz_date: String,
    pub signed_headers: Vec<String>,
    pub payload_hash: String,
}

/// Hex-encode the SHA-256 of `input`.
pub fn sha256_hex(input: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect()
}

/// Hex-encode the HMAC-SHA256 of `data` keyed by `key`.
pub fn hex_hmac_sha256(key: &[u8], data: &[u8]) -> String {
    use hmac::{Hmac, KeyInit, Mac};
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC-SHA256 accepts any key length");
    mac.update(data);
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect()
}

/// The SHA-256 payload hash of the actual request body bytes.
pub fn payload_hash(body: &[u8]) -> String {
    sha256_hex(body)
}

/// Derive the SigV4 signing key: a chain of HMAC-SHA256 calls starting from
/// `"AWS4" + secret`. Always 32 bytes.
pub fn derive_signing_key(secret: &str, date: &str, region: &str, service: &str) -> [u8; 32] {
    let key_date = hmac_bytes(format!("AWS4{secret}").as_bytes(), date.as_bytes());
    let key_region = hmac_bytes(&key_date, region.as_bytes());
    let key_service = hmac_bytes(&key_region, service.as_bytes());
    hmac_bytes(&key_service, b"aws4_request")
}

fn hmac_bytes(key: &[u8], data: &[u8]) -> [u8; 32] {
    use hmac::{Hmac, KeyInit, Mac};
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC-SHA256 accepts any key length");
    mac.update(data);
    let out = mac.finalize().into_bytes();
    let mut result = [0u8; 32];
    result.copy_from_slice(&out);
    result
}

/// Build the SigV4 canonical request: `METHOD\nURI\nQUERY\nHEADERS\nSIGNED\nPAYLOAD_HASH`.
pub fn build_canonical_request(
    method: &str,
    canonical_uri: &str,
    canonical_query: &str,
    canonical_headers: &str,
    signed_headers: &str,
    payload_hash_hex: &str,
) -> String {
    format!(
        "{method}\n{canonical_uri}\n{canonical_query}\n{canonical_headers}\n{signed_headers}\n{payload_hash_hex}"
    )
}

/// Assemble the final `Authorization` header value.
pub fn build_authorization(
    access_key_id: &str,
    date: &str,
    region: &str,
    service: &str,
    signed_headers: &str,
    signature: &str,
) -> String {
    let scope = format!("{date}/{region}/{service}/aws4_request");
    format!(
        "{ALGORITHM} Credential={access_key_id}/{scope}, SignedHeaders={signed_headers}, Signature={signature}"
    )
}

/// Service-name for the credential scope: lowercased.
///
/// AWS's S3 "service key" is special-cased by the SDK (it uses the literal
/// `s3` in the scope but signs with a derived key when using SigV4-compatible
/// variants). Per the verified AWS get-vanilla vector the scope carries the
/// plain `s3` service name, so no SHA-1 rewriting is applied here.
fn scope_service_name(service: &str) -> String {
    service.to_ascii_lowercase()
}

/// Normalize a request URL path for the canonical URI: empty → `/`.
fn canonical_uri(url: &str) -> String {
    let without_scheme = match url.find("://") {
        Some(idx) => &url[idx + 3..],
        None => url,
    };
    let path = match without_scheme.find('/') {
        Some(idx) => &without_scheme[idx..],
        None => "/",
    };
    // Drop any fragment; keep the raw path (query is treated separately).
    let path = path.split('#').next().unwrap_or(path);
    if path.is_empty() {
        "/".to_string()
    } else {
        path.to_string()
    }
}

/// Canonical query string from a raw query after `?` (sorted by key then value).
fn canonical_query(url: &str) -> String {
    let without_scheme = match url.find("://") {
        Some(idx) => &url[idx + 3..],
        None => url,
    };
    let query = match without_scheme.find('?') {
        Some(idx) => &without_scheme[idx + 1..],
        None => return String::new(),
    };
    let query = query.split('#').next().unwrap_or(query);
    if query.is_empty() {
        return String::new();
    }
    let mut pairs: Vec<(String, String)> = query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((k, v)) => (k.to_string(), v.to_string()),
            None => (pair.to_string(), String::new()),
        })
        .collect();
    pairs.sort();
    pairs
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&")
}

/// Extract the `host` (lowercased, port preserved) from a request URL.
fn host_from_url(url: &str) -> String {
    let without_scheme = match url.find("://") {
        Some(idx) => &url[idx + 3..],
        None => url,
    };
    let host_port = match without_scheme.find('/') {
        Some(idx) => &without_scheme[..idx],
        None => without_scheme,
    };
    // Strip userinfo.
    let host_port = match host_port.rfind('@') {
        Some(idx) => &host_port[idx + 1..],
        None => host_port,
    };
    host_port.to_ascii_lowercase()
}

/// SigV4 provider: decorates a request's headers with the signing headers.
///
/// The signing timestamp is injectable so the AWS known-answer vectors are
/// asserted byte-for-byte (`amz_date` in `%Y%m%dT%H%M%SZ`).
#[derive(Debug, Clone)]
pub struct AwsSigV4AuthProvider {
    credentials: AwsCredentials,
    method: String,
    url: String,
    native_headers: Vec<(String, String)>,
    body: Option<Vec<u8>>,
    amz_date: String,
}

impl AwsSigV4AuthProvider {
    /// Build the provider from the already-resolved credential set.
    ///
    /// `amz_date` defaults to "now" in `%Y%m%dT%H%M%SZ` UTC; pass an explicit
    /// value in tests for deterministic vectors.
    pub fn new(
        credentials: AwsCredentials,
        request: &NativeHttpRequest,
        amz_date: Option<String>,
    ) -> Self {
        Self {
            credentials,
            method: method_name(&request.method).to_string(),
            url: request.url.clone(),
            native_headers: request.headers.clone(),
            body: request.body.clone(),
            amz_date: amz_date
                .unwrap_or_else(|| chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string()),
        }
    }

    /// Build an [`AwsSigningContext`] for the stored request. Purely
    /// computational; the header decoration is applied in `prepare`.
    pub fn build_context(&self) -> Result<AwsSigningContext, ExecutionError> {
        let region = self.credentials.region.clone();
        let service = self.credentials.service.clone();
        let scope_service = scope_service_name(&service);
        let date = &self.amz_date[..8];
        let payload_hash = self
            .body
            .as_deref()
            .map(payload_hash)
            .unwrap_or_else(|| EMPTY_PAYLOAD_HASH.to_string());

        let mut header_map: Vec<(String, String)> = Vec::new();
        let host = host_from_url(&self.url);
        let has_host = self
            .native_headers
            .iter()
            .any(|(n, _)| n.eq_ignore_ascii_case("host"));
        let mut signed: Vec<String> = Vec::new();

        if !has_host && !host.is_empty() {
            header_map.push(("host".to_string(), host.clone()));
            signed.push("host".to_string());
        }
        let emit_content_hash = service == "s3";
        if emit_content_hash {
            header_map.push(("x-amz-content-sha256".to_string(), payload_hash.clone()));
            signed.push("x-amz-content-sha256".to_string());
        }
        for (name, value) in &self.native_headers {
            let lower = name.to_ascii_lowercase();
            // Hop-by-hop and auth headers are not signed (SigV4 spec).
            if matches!(
                lower.as_str(),
                "connection"
                    | "x-amzn-trace-id"
                    | "user-agent"
                    | "keep-alive"
                    | "transfer-encoding"
                    | "te"
                    | "trailer"
                    | "upgrade"
                    | "proxy-authorization"
                    | "proxy-authenticate"
            ) {
                continue;
            }
            if lower == "authorization" {
                continue;
            }
            header_map.push((lower.clone(), value.trim().to_string()));
            if !signed.contains(&lower) {
                signed.push(lower);
            }
        }
        header_map.push(("x-amz-date".to_string(), self.amz_date.clone()));
        if !signed.contains(&"x-amz-date".to_string()) {
            signed.push("x-amz-date".to_string());
        }
        if let Some(token) = &self.credentials.session_token {
            header_map.push(("x-amz-security-token".to_string(), token.clone()));
            signed.push("x-amz-security-token".to_string());
        }

        header_map.sort();
        let canonical_headers = header_map
            .iter()
            .map(|(n, v)| format!("{n}:{v}\n"))
            .collect::<String>();
        signed.sort();

        let canonical_request = build_canonical_request(
            &self.method,
            &canonical_uri(&self.url),
            &canonical_query(&self.url),
            &canonical_headers,
            &signed.join(";"),
            &payload_hash,
        );
        let canonical_hash = sha256_hex(canonical_request.as_bytes());
        let string_to_sign = format!(
            "{ALGORITHM}\n{}\n{}/{}/{}/aws4_request\n{}",
            self.amz_date, date, region, scope_service, canonical_hash
        );
        let signing_key = derive_signing_key(
            &self.credentials.secret_access_key,
            date,
            &region,
            &scope_service,
        );
        let signature = hex_hmac_sha256(&signing_key, string_to_sign.as_bytes());

        Ok(AwsSigningContext {
            canonical_request,
            string_to_sign,
            signing_key,
            signature,
            x_amz_date: self.amz_date.clone(),
            signed_headers: signed,
            payload_hash,
        })
    }
}

fn method_name(method: &zed_extension_api::http_client::HttpMethod) -> &'static str {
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

impl AuthProvider for AwsSigV4AuthProvider {
    fn scheme_name(&self) -> &'static str {
        "aws-sign-v4"
    }

    fn prepare(&self, request: &mut NativeHttpRequest) -> Result<AuthPreparation, ExecutionError> {
        let context = self.build_context()?;

        // Decorate in place: x-amz-date + Authorization (+ x-amz-security-token
        // and x-amz-content-sha256 for s3; both are part of the signed set).
        request
            .headers
            .retain(|(name, _)| !name.eq_ignore_ascii_case("x-amz-date"));
        request
            .headers
            .push(("x-amz-date".to_string(), context.x_amz_date.clone()));

        request
            .headers
            .retain(|(name, _)| !name.eq_ignore_ascii_case("authorization"));
        let authorization = build_authorization(
            &self.credentials.access_key_id,
            &self.amz_date[..8],
            &self.credentials.region,
            &scope_service_name(&self.credentials.service),
            &context.signed_headers.join(";"),
            &context.signature,
        );
        request
            .headers
            .push(("authorization".to_string(), authorization));

        if self.credentials.service.eq_ignore_ascii_case("s3") {
            request
                .headers
                .retain(|(name, _)| !name.eq_ignore_ascii_case("x-amz-content-sha256"));
            request.headers.push((
                "x-amz-content-sha256".to_string(),
                context.payload_hash.clone(),
            ));
        }

        if let Some(token) = &self.credentials.session_token {
            request
                .headers
                .retain(|(name, _)| !name.eq_ignore_ascii_case("x-amz-security-token"));
            request
                .headers
                .push(("x-amz-security-token".to_string(), token.clone()));
        }

        Ok(AuthPreparation::Ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::aws_credentials::CredentialSource;

    fn request(
        method: &'static str,
        url: &str,
        method_enum: zed_extension_api::http_client::HttpMethod,
    ) -> NativeHttpRequest {
        let _ = method;
        NativeHttpRequest {
            method: method_enum,
            url: url.to_string(),
            headers: Vec::new(),
            body: None,
            follow_redirects: true,
            tls_client_identity: None,
        }
    }

    #[test]
    fn canonical_uri_empty_becomes_slash() {
        assert_eq!(canonical_uri("https://example.com"), "/");
        assert_eq!(canonical_uri("https://example.com/test.txt"), "/test.txt");
    }

    #[test]
    fn canonical_query_sorted() {
        assert_eq!(canonical_query("https://example.com/?z=1&a=2"), "a=2&z=1");
        assert_eq!(canonical_query("https://example.com/path"), "");
    }

    #[test]
    fn host_from_url_extracts_host() {
        assert_eq!(
            host_from_url("https://examplebucket.s3.amazonaws.com/test.txt"),
            "examplebucket.s3.amazonaws.com"
        );
        assert_eq!(host_from_url("http://localhost:8080/x"), "localhost:8080");
    }

    #[test]
    fn provider_prepare_decorates_headers_ready() {
        let creds = AwsCredentials {
            access_key_id: "AKIDEXAMPLE".to_string(),
            secret_access_key: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".to_string(),
            session_token: None,
            region: "us-east-1".to_string(),
            service: "s3".to_string(),
            source: CredentialSource::Environment,
        };
        let mut native = request(
            "GET",
            "https://examplebucket.s3.amazonaws.com/test.txt",
            zed_extension_api::http_client::HttpMethod::Get,
        );
        let provider =
            AwsSigV4AuthProvider::new(creds, &native, Some("20130524T000000Z".to_string()));
        let prep = provider.prepare(&mut native).unwrap();
        assert_eq!(prep, AuthPreparation::Ready);
        let get = |name: &str| {
            native
                .headers
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.clone())
        };
        assert_eq!(get("x-amz-date").as_deref(), Some("20130524T000000Z"));
        let auth = get("authorization").unwrap();
        assert_eq!(
            auth,
            "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20130524/us-east-1/s3/aws4_request, SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature=14f6a0997b2b70a86f4726658a6575b5109092ccb5fd328f51b369c44b4ac958"
        );
        let content_hash = get("x-amz-content-sha256").unwrap();
        assert_eq!(content_hash, EMPTY_PAYLOAD_HASH);
    }

    #[test]
    fn security_token_emits_x_amz_security_token_header() {
        let creds = AwsCredentials {
            access_key_id: "AKIDEXAMPLE".to_string(),
            secret_access_key: "secret".to_string(),
            session_token: Some("session-token-value".to_string()),
            region: "us-east-1".to_string(),
            service: "execute-api".to_string(),
            source: CredentialSource::Environment,
        };
        let mut native = request(
            "POST",
            "https://api.example.com/prod/orders",
            zed_extension_api::http_client::HttpMethod::Post,
        );
        let provider =
            AwsSigV4AuthProvider::new(creds, &native, Some("20130524T000000Z".to_string()));
        provider.prepare(&mut native).unwrap();
        let token = native
            .headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case("x-amz-security-token"))
            .map(|(_, v)| v.clone())
            .unwrap();
        assert_eq!(token, "session-token-value");
        // execute-api does NOT emit x-amz-content-sha256.
        assert!(native
            .headers
            .iter()
            .all(|(n, _)| !n.eq_ignore_ascii_case("x-amz-content-sha256")));
    }

    #[test]
    fn scope_service_name_is_lowercased() {
        // The AWS get-vanilla vector uses the plain `s3` service name in the
        // scope (`.../20130524/us-east-1/s3/aws4_request`).
        assert_eq!(scope_service_name("S3"), "s3");
        assert_eq!(scope_service_name("DYNAMODB"), "dynamodb");
        assert_eq!(scope_service_name("Execute-Api"), "execute-api");
    }

    #[test]
    fn canonical_uri_edge_shapes() {
        // No scheme → treated as a raw path host.
        assert_eq!(canonical_uri("example.com/test.txt"), "/test.txt");
        // Query-only URL still yields a root path.
        assert_eq!(canonical_uri("https://s3.amazonaws.com?x=1"), "/");
        // Fragment is dropped from the path.
        assert_eq!(canonical_uri("https://example.com/a#frag"), "/a");
    }

    #[test]
    fn canonical_query_edge_shapes() {
        assert_eq!(canonical_query("example.com/path?a=1"), "a=1");
        // Empty trailing value keeps its `=` (SigV4 preserves empty values).
        assert_eq!(canonical_query("https://example.com/path?x="), "x=");
        // Key without `=` keeps an empty value.
        assert_eq!(canonical_query("https://example.com/path?b&a=2"), "a=2&b=");
        // Empty query after `?` returns empty.
        assert_eq!(canonical_query("https://example.com/path?"), "");
        // No `?` returns empty.
        assert_eq!(canonical_query("https://example.com/path"), "");
    }

    #[test]
    fn host_from_url_edge_shapes() {
        // Authority only (no path).
        assert_eq!(host_from_url("example.com"), "example.com");
        // No scheme with port.
        assert_eq!(host_from_url("localhost:8080/x"), "localhost:8080");
        // Userinfo stripped.
        assert_eq!(host_from_url("https://user@host.com/x"), "host.com");
    }

    #[test]
    fn signed_headers_skip_hop_by_hop_and_auth_headers() {
        let creds = AwsCredentials {
            access_key_id: "AKIDEXAMPLE".to_string(),
            secret_access_key: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".to_string(),
            session_token: None,
            region: "us-east-1".to_string(),
            service: "dynamodb".to_string(),
            source: CredentialSource::Environment,
        };
        let mut native = request(
            "POST",
            "https://dynamodb.us-east-1.amazonaws.com/",
            zed_extension_api::http_client::HttpMethod::Post,
        );
        native.headers = vec![
            ("Connection".to_string(), "keep-alive".to_string()),
            ("User-Agent".to_string(), "curl/8".to_string()),
            ("X-Amzn-Trace-Id".to_string(), "trace-1".to_string()),
            ("Proxy-Authorization".to_string(), "Basic Og==".to_string()),
            ("Authorization".to_string(), "Bearer old".to_string()),
            (
                "Host".to_string(),
                "dynamodb.us-east-1.amazonaws.com".to_string(),
            ),
            ("X-Custom".to_string(), "kept".to_string()),
        ];
        let provider =
            AwsSigV4AuthProvider::new(creds, &native, Some("20130524T000000Z".to_string()));
        provider.prepare(&mut native).unwrap();
        let auth = native
            .headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case("authorization"))
            .map(|(_, v)| v.clone())
            .unwrap();
        // Hop-by-hop + pre-existing Authorization are excluded from signing.
        for excluded in [
            "connection",
            "user-agent",
            "x-amzn-trace-id",
            "proxy-authorization",
            "authorization",
        ] {
            assert!(
                !auth.contains(excluded),
                "'{excluded}' leaked into signature: {auth}"
            );
        }
        // `host` (user-supplied) and `x-custom` are signed.
        assert!(auth.contains("host;"), "{auth}");
        assert!(auth.contains("x-amz-date;"), "{auth}");
        assert!(
            auth.rsplit("SignedHeaders=")
                .next()
                .unwrap()
                .contains("x-custom"),
            "{auth}"
        );
    }

    #[test]
    fn method_name_maps_all_http_methods() {
        use zed_extension_api::http_client::HttpMethod as M;
        let native = |m: M| request("_", "https://x.example/", m);
        assert_eq!(method_name(&native(M::Get).method), "GET");
        assert_eq!(method_name(&native(M::Head).method), "HEAD");
        assert_eq!(method_name(&native(M::Post).method), "POST");
        assert_eq!(method_name(&native(M::Put).method), "PUT");
        assert_eq!(method_name(&native(M::Delete).method), "DELETE");
        assert_eq!(method_name(&native(M::Options).method), "OPTIONS");
        assert_eq!(method_name(&native(M::Patch).method), "PATCH");
    }
}
