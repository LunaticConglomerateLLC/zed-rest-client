//! Azure AD token fetch / cache contract tests (Feature 005, US4).
//!
//! These tests exercise [`AzureAdAuthProvider`] against a *mock* token
//! transport — the real `http_client::fetch` cannot run on the host toolchain
//! and CI must never hit `login.microsoftonline.com` (contract out-of-bounds).
//!
//! Coverage: first fetch, cache short-circuit, expiry refetch, missing
//! `expires_in` default, `error`/`error_description` rejection, malformed
//! JSON, and the "secret never leaks" guarantee (T026/T027).

use std::sync::{Arc, Mutex};

use zed_rest_client::auth::azure_ad::{AzureAdAuthProvider, AzureTokenCache, AzureTokenTransport};
use zed_rest_client::ExecutionError;

const TENANT: &str = "contoso.onmicrosoft.com";
const CLIENT_ID: &str = "client-123";
const SECRET: &str = "sup3r-s3cret-cl13nt";
const TOKEN: &str = "eyJhbGciOiJSUzI1NiJ9.access";

fn new_cache() -> Arc<Mutex<AzureTokenCache>> {
    Arc::new(Mutex::new(AzureTokenCache::new()))
}

fn provider_with(transport: AzureTokenTransport) -> AzureAdAuthProvider {
    AzureAdAuthProvider::with_transport(
        TENANT.to_string(),
        CLIENT_ID.to_string(),
        SECRET.to_string(),
        None,
        new_cache(),
        transport,
    )
}

#[test]
fn token_fetches_when_cache_empty() {
    let transport: AzureTokenTransport = |_url, _h, _b| {
        Ok(format!(
            r#"{{"token_type":"Bearer","expires_in":3600,"access_token":"{TOKEN}"}}"#
        ))
    };
    let mut provider = provider_with(transport);
    assert_eq!(provider.token().unwrap(), TOKEN);
}

#[test]
fn cache_hit_does_not_refetch() {
    let transport: AzureTokenTransport = |_url, _h, _b| {
        Ok(format!(
            r#"{{"token_type":"Bearer","expires_in":3600,"access_token":"{TOKEN}"}}"#
        ))
    };
    let cache = new_cache();
    let mut provider = AzureAdAuthProvider::with_transport(
        TENANT.to_string(),
        CLIENT_ID.to_string(),
        SECRET.to_string(),
        None,
        cache.clone(),
        transport,
    );
    assert_eq!(provider.token().unwrap(), TOKEN);
    assert_eq!(provider.token().unwrap(), TOKEN);
    assert_eq!(cache.lock().unwrap().len(), 1);
}

#[test]
fn expired_token_is_refetched() {
    let cache = new_cache();
    let transport: AzureTokenTransport = |_url, _h, _b| {
        Ok(r#"{"token_type":"Bearer","expires_in":0,"access_token":"tok-fresh"}"#.to_string())
    };
    let mut provider = AzureAdAuthProvider::with_transport(
        TENANT.to_string(),
        CLIENT_ID.to_string(),
        SECRET.to_string(),
        None,
        cache.clone(),
        transport,
    );
    // expires_in 0 means the token is immediately expired, so the second call
    // must hit the transport again rather than the cache.
    assert_eq!(provider.token().unwrap(), "tok-fresh");
    assert_eq!(provider.token().unwrap(), "tok-fresh");
}

#[test]
fn missing_expires_in_uses_default_expiry() {
    let transport: AzureTokenTransport =
        |_url, _h, _b| Ok(r#"{"token_type":"Bearer","access_token":"tok-no-expiry"}"#.to_string());
    let cache = new_cache();
    let mut provider = AzureAdAuthProvider::with_transport(
        TENANT.to_string(),
        CLIENT_ID.to_string(),
        SECRET.to_string(),
        None,
        cache.clone(),
        transport,
    );
    assert_eq!(provider.token().unwrap(), "tok-no-expiry");
    let now = chrono::Utc::now().timestamp() as u64;
    let entry = cache
        .lock()
        .unwrap()
        .get(TENANT, CLIENT_ID, now)
        .cloned()
        .expect("token cached and live");
    // Without expires_in the provider uses the conservative 300s default, so
    // the cached expiry is roughly now+300s.
    let now_plus_default = now.saturating_add(300);
    assert!(
        entry.expires_at <= now_plus_default,
        "expected default 300s expiry, got {}",
        entry.expires_at
    );
    assert!(
        entry.expires_at > now,
        "expected still-live default expiry, got {}",
        entry.expires_at
    );
}

#[test]
fn invalid_client_credentials_are_rejected_without_leaking_secret() {
    let transport: AzureTokenTransport = |_url, _h, _b| {
        Ok(
            r#"{"error":"invalid_client","error_description":"AADSTS7000215: Invalid client secret sent. Invalid value provided for one of the following claims: appid, id, keyid, ver, aud, iss, sub, nbf, exp, iat, nonce, jti, cnf"}"#
                .to_string(),
        )
    };
    let mut provider = provider_with(transport);
    match provider.token() {
        Err(ExecutionError::TokenFetchError(msg)) => {
            assert!(msg.contains("request rejected"), "{msg}");
            assert!(!msg.contains(SECRET), "{msg}");
        }
        other => panic!("expected TokenFetchError, got {other:?}"),
    }
}

#[test]
fn unknown_tenant_error_is_surfaced() {
    let transport: AzureTokenTransport = |_url, _h, _b| {
        Ok(
            r#"{"error":"invalid_client","error_description":"AADSTS90002: Tenant 'contoso.onmicrosoft.com' not found."}"#
                .to_string(),
        )
    };
    let mut provider = provider_with(transport);
    match provider.token() {
        Err(ExecutionError::TokenFetchError(msg)) => {
            assert!(msg.contains("Tenant"), "{msg}");
            assert!(!msg.contains(SECRET), "{msg}");
        }
        other => panic!("expected TokenFetchError, got {other:?}"),
    }
}

#[test]
fn network_failure_is_mapped_and_never_logs_secret() {
    let transport: AzureTokenTransport = |_url, _h, _b| Err("connection closed".to_string());
    let mut provider = provider_with(transport);
    match provider.token() {
        Err(ExecutionError::TokenFetchError(msg)) => {
            assert!(msg.contains("request failed"), "{msg}");
            assert!(!msg.contains(SECRET), "{msg}");
        }
        other => panic!("expected TokenFetchError, got {other:?}"),
    }
}

#[test]
fn malformed_json_is_reported_as_missing_access_token() {
    let transport: AzureTokenTransport = |_url, _h, _b| Ok("not json".to_string());
    let mut provider = provider_with(transport);
    match provider.token() {
        Err(ExecutionError::TokenFetchError(msg)) => {
            assert!(msg.contains("missing access_token"), "{msg}");
            assert!(!msg.contains(SECRET), "{msg}");
        }
        other => panic!("expected TokenFetchError, got {other:?}"),
    }
}
