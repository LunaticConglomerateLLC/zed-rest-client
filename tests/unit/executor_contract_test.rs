//! Contract tests for the native HTTP engine (User Story 1).
//!
//! Test-first per the constitution TDD mandate: these assert the public
//! contract between the domain request model and the Zed host `http_client`
//! representation, plus timeout/error-mapping guarantees.

extern crate zed_rest_client;

use zed_rest_client::variables::auth::AuthDirective;
use zed_rest_client::variables::environment::EnvironmentManager;
use zed_rest_client::variables::resolver::ResolutionScopes;
use zed_rest_client::{
    resolve_request, ExecutionError, ExecutionMode, ExecutionStatus, HttpMethod, HttpRequest,
    NativeHttpRequest, RequestExecution,
};

/// Build a minimal GET `HttpRequest`.
fn get(url: &str) -> HttpRequest {
    HttpRequest::builder()
        .method(HttpMethod::GET)
        .url(url.to_string())
        .build()
}

/// A GET request must convert to a valid native host request without error.
#[test]
fn native_request_builds_for_get() {
    let request = get("https://httpbin.org/get");
    let native = NativeHttpRequest::try_from(&request).expect("supported GET method must convert");
    assert!(native.into_zed_request().is_ok());
}

/// A custom/unsupported method must surface as an unsupported-method error.
#[test]
fn custom_method_maps_to_unsupported_error() {
    let mut request = get("https://httpbin.org/get");
    request.method = HttpMethod::Custom("PROPPATCH".to_string());
    match NativeHttpRequest::try_from(&request) {
        Err(ExecutionError::UnsupportedMethod(m)) if m == "PROPPATCH" => {}
        other => panic!("expected UnsupportedMethod(PROPPATCH), got {:?}", other),
    }
}

/// Headers and body must round-trip into the native request representation.
#[test]
fn headers_and_body_round_trip() {
    let mut request = get("https://httpbin.org/post");
    request.method = HttpMethod::POST;
    let mut headers = std::collections::HashMap::new();
    headers.insert("content-type".to_string(), "application/json".to_string());
    request.headers = headers;
    request.body = Some("{\"a\":1}".to_string());

    let native = NativeHttpRequest::try_from(&request).expect("POST converts");
    assert!(native
        .headers
        .contains(&("content-type".to_string(), "application/json".to_string())));
    assert_eq!(native.body, Some(br#"{"a":1}"#.to_vec()));
}

/// A POST without a body must still produce a valid native request
/// (body present is optional in the host representation).
#[test]
fn post_without_body_builds_valid_request() {
    let mut request = get("https://httpbin.org/post");
    request.method = HttpMethod::POST;
    let native = NativeHttpRequest::try_from(&request).expect("POST without body converts");
    assert!(native.into_zed_request().is_ok());
}

/// CLI mode must surface a tool-not-installed error through the executor.
#[test]
fn cli_mode_falls_back_to_tool_not_installed() {
    let mut exec = RequestExecution::new(get("https://httpbin.org/get"));
    let err = exec
        .execute(ExecutionMode::Cli.as_str(), 1024, None)
        .expect_err("cli mode must be a stub error");
    match err {
        ExecutionError::ToolNotInstalled(tool) => assert_eq!(tool, "httpYac"),
        other => panic!("expected ToolNotInstalled(httpYac), got {:?}", other),
    }
}

/// A failed execution records `Failed` status and stores the error.
#[test]
fn failed_execution_records_status_failed() {
    let mut exec = RequestExecution::new(get("https://httpbin.org/get"));
    let _ = exec.execute(ExecutionMode::Cli.as_str(), 1024, None);
    assert_eq!(exec.status, ExecutionStatus::Failed);
    assert!(exec.error.is_some());
    assert!(exec.is_failed());
}

/// CLI mode must surface a tool-not-installed error through the executor
/// with an explicit (empty) resolution scope.
#[test]
fn load_scopes_none_passes_through_unchanged() {
    let scopes: ResolutionScopes<'static> = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: None,
    };
    let mut exec = RequestExecution::new(get("https://httpbin.org/get"));
    let err = exec
        .execute(ExecutionMode::Cli.as_str(), 1024, Some(&scopes))
        .expect_err("cli mode must be a stub error");
    assert!(matches!(err, ExecutionError::ToolNotInstalled(_)));
}

/// A request whose URL holds `{{placeholder}}` must be resolved before dispatch.
#[test]
fn resolves_url_header_and_body() {
    let mut env = EnvironmentManager::load(
        Some(r#"{"dev":{"host":"localhost","port":"3000","token":"s3cret"}}"#),
        Default::default(),
    )
    .unwrap();
    env.set_active(Some("dev".to_string())).unwrap();
    let scopes = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: Some(&env),
    };

    let mut headers = std::collections::HashMap::new();
    headers.insert("authorization".to_string(), "Bearer {{token}}".to_string());
    let request = HttpRequest::builder()
        .method(HttpMethod::POST)
        .url("http://{{host}}:{{port}}/health".to_string())
        .headers(headers)
        .body(Some(r#"{"key":"{{token}}"}"#.to_string()))
        .build();

    let (resolved, report) = resolve_request(&request, &scopes);
    assert_eq!(resolved.url, "http://localhost:3000/health");
    assert_eq!(
        resolved.headers.get("authorization").map(String::as_str),
        Some("Bearer s3cret")
    );
    assert_eq!(resolved.body.as_deref(), Some(r#"{"key":"s3cret"}"#));
    assert!(!report.is_failed());
    assert!(report.entries.iter().all(|e| e.resolved));
}

/// An undefined variable in the URL must block execution entirely: the
/// request is never dispatched (native path never reached).
#[test]
fn undefined_variable_blocks_execution() {
    let scopes: ResolutionScopes<'static> = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: None,
    };
    let mut exec = RequestExecution::new(get("https://example.com/{{missing}}"));

    let err = exec
        .execute(ExecutionMode::Native.as_str(), 1024, Some(&scopes))
        .expect_err("undefined variable must block execution");
    match err {
        ExecutionError::UndefinedVariable(name) => assert_eq!(name, "missing"),
        other => panic!("expected UndefinedVariable(missing), got {:?}", other),
    }
    assert_eq!(exec.status, ExecutionStatus::Failed);
    assert!(exec.is_failed());
}

/// A circular reference must block with a cycle error rather than hang.
#[test]
fn circular_reference_blocks_execution() {
    let mut env = EnvironmentManager::load(
        Some(r#"{"dev":{"a":"{{b}}","b":"{{a}}"}}"#),
        Default::default(),
    )
    .unwrap();
    env.set_active(Some("dev".to_string())).unwrap();
    let scopes = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: Some(&env),
    };
    let mut exec = RequestExecution::new(get("https://example.com/{{a}}"));

    let err = exec
        .execute(ExecutionMode::Native.as_str(), 1024, Some(&scopes))
        .expect_err("circular reference must block execution");
    assert!(matches!(err, ExecutionError::VariableCycle(_)));
}

/// T038 RED: an `@auth basic` directive must place the RFC-4648 `Basic`
/// header on the dispatched native request, resolving credentials first
/// (FR-008).
#[test]
fn auth_basic_directive_sets_authorization_header() {
    let mut env = EnvironmentManager::load(
        Some(r#"{"dev":{"username":"admin","password":"s3cret"}}"#),
        Default::default(),
    )
    .unwrap();
    env.set_active(Some("dev".to_string())).unwrap();
    let scopes = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: Some(&env),
    };
    let request = HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("https://httpbin.org/basic-auth/admin/s3cret".to_string())
        .auth(Some(AuthDirective::Basic {
            username: "{{username}}".to_string(),
            password: "{{password}}".to_string(),
        }))
        .build();

    let result = resolve_request(&request, &scopes);
    assert!(!result.1.is_failed());
    let native = NativeHttpRequest::try_from(&result.0).expect("resolved request converts");
    let auth = native
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
        .expect("authorization header present");
    assert_eq!(auth.1, "Basic YWRtaW46czNjcmV0");
}

/// T038 RED: an `@auth bearer` directive resolves the token against the
/// environment and emits `Bearer <token>` (quickstart scenario 10).
#[test]
fn auth_bearer_directive_sets_authorization_header() {
    let mut env =
        EnvironmentManager::load(Some(r#"{"dev":{"token":"s3cret"}}"#), Default::default())
            .unwrap();
    env.set_active(Some("dev".to_string())).unwrap();
    let scopes = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: Some(&env),
    };
    let request = HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("https://httpbin.org/bearer".to_string())
        .auth(Some(AuthDirective::Bearer {
            token: "{{token}}".to_string(),
        }))
        .build();

    let result = resolve_request(&request, &scopes);
    assert!(!result.1.is_failed());
    let native = NativeHttpRequest::try_from(&result.0).expect("resolved request converts");
    let auth = native
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
        .expect("authorization header present");
    assert_eq!(auth.1, "Bearer s3cret");
}

/// T038 RED: an undefined credential in a bearer directive must block
/// execution with `UndefinedVariable` (US5 AS4).
#[test]
fn auth_undefined_credential_blocks_execution() {
    let scopes: ResolutionScopes<'static> = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: None,
    };
    let request = HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("https://httpbin.org/bearer".to_string())
        .auth(Some(AuthDirective::Bearer {
            token: "{{token}}".to_string(),
        }))
        .build();

    let result = resolve_request(&request, &scopes);
    assert!(result.1.is_failed());
    // The report must expose the credential as a synthetic failed entry.
    let failed = result.1.first_failure().expect("a failed entry");
    let issues = result.1.issues();
    assert!(!issues.is_empty());
    assert!(failed.reason.is_some());
    let mut exec = RequestExecution::new(request);
    let err = exec
        .execute(ExecutionMode::Native.as_str(), 1024, Some(&scopes))
        .expect_err("undefined credential must block execution");
    assert!(matches!(err, ExecutionError::UndefinedVariable(_)));
}

/// A disabled `@auth none` directive must resolve to no header at all
/// (pass-through branch of the directive matcher).
#[test]
fn auth_none_directive_produces_no_header() {
    let scopes: ResolutionScopes<'static> = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: None,
    };
    let request = HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("https://example.com".to_string())
        .auth(Some(AuthDirective::None))
        .build();

    let (resolved, report) = resolve_request(&request, &scopes);
    assert!(!report.is_failed());
    assert!(resolved.headers.is_empty());
}

/// A Basic directive whose credentials do not resolve must skip the header
/// entirely rather than emit a malformed `Authorization` value.
#[test]
fn auth_basic_missing_credential_skips_header() {
    let scopes: ResolutionScopes<'static> = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: None,
    };
    let request = HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("https://example.com".to_string())
        .auth(Some(AuthDirective::Basic {
            username: "{{user}}".to_string(),
            password: "s3cret".to_string(),
        }))
        .build();

    let (resolved, report) = resolve_request(&request, &scopes);
    assert!(report.is_failed());
    assert!(resolved.headers.is_empty());
}

/// A Basic directive whose *resolved* credentials are non-ASCII trips the
/// RFC-4648 header builder; the failure is recorded as a synthetic `auth`
/// entry in the report and blocks execution (FR-008).
#[test]
fn auth_basic_non_ascii_creds_record_failed_auth_entry() {
    let mut env = EnvironmentManager::load(
        Some(r#"{"dev":{"user":"user\u00e9","pass":"s\u00e9cret"}}"#),
        Default::default(),
    )
    .unwrap();
    env.set_active(Some("dev".to_string())).unwrap();
    let scopes = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: Some(&env),
    };
    let request = HttpRequest::builder()
        .method(HttpMethod::GET)
        .url("https://example.com".to_string())
        .auth(Some(AuthDirective::Basic {
            username: "{{user}}".to_string(),
            password: "{{pass}}".to_string(),
        }))
        .build();

    let (_, report) = resolve_request(&request, &scopes);
    assert!(report.is_failed());
    let failed = report.first_failure().expect("auth failure recorded");
    assert_eq!(failed.name, "auth");

    let mut exec = RequestExecution::new(request);
    let err = exec
        .execute(ExecutionMode::Native.as_str(), 1024, Some(&scopes))
        .expect_err("non-ASCII basic creds must block execution");
    assert!(matches!(err, ExecutionError::UndefinedVariable(_)));
}

/// A dynamic variable with malformed arguments surfaces as
/// `InvalidDynamicArgs` (the Dynamic branch of `blocking_error`).
#[test]
fn dynamic_failure_surfaces_as_invalid_dynamic_args() {
    let scopes: ResolutionScopes<'static> = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: None,
    };
    let mut exec = RequestExecution::new(get("https://example.com/{{$randomInt a b}}"));

    let err = exec
        .execute(ExecutionMode::Native.as_str(), 1024, Some(&scopes))
        .expect_err("failing dynamic args must block execution");
    assert!(matches!(err, ExecutionError::InvalidDynamicArgs(_)));
    assert!(exec.is_failed());
}

/// `is_successful` is only true once execution completes; pending and failed
/// executions report false.
#[test]
fn is_successful_is_false_for_pending_and_failed() {
    let mut exec = RequestExecution::new(get("https://example.com"));
    assert!(!exec.is_successful());
    assert!(!exec.is_failed());

    let _ = exec.execute(ExecutionMode::Cli.as_str(), 1024, None);
    assert!(!exec.is_successful());
    assert!(exec.is_failed());
}
