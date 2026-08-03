//! Unit tests for the variables resolver (T005/T006/T007).
//!
//! Written test-first per the TDD mandate: these tests drive the resolver's
//! tokenizer, precedence chain, redaction and report shape.

extern crate zed_rest_client;

use zed_rest_client::variables::environment::EnvironmentManager;
use zed_rest_client::variables::resolver::{
    resolve, ResolutionReport, ResolutionScopes, VariableKind, REDACTED,
};
use zed_rest_client::variables::response_store::ResponseVariableStore;

/// A resolver with no environment, no response store — tests standalone behavior.
fn no_scopes() -> ResolutionScopes<'static> {
    ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: None,
    }
}

#[test]
fn test_plain_text_passes_through() {
    let scopes = no_scopes();
    let result = resolve("GET /api/users HTTP/1.1", &scopes);
    assert_eq!(result.text, "GET /api/users HTTP/1.1");
    assert!(!result.failed());
}

#[test]
fn test_undefined_variable_records_failed_entry() {
    let scopes = no_scopes();
    let result = resolve("{{missing}}", &scopes);
    assert_eq!(result.text, "{{missing}}");
    assert!(result.failed());
    let failed = result.report.first_failure().unwrap();
    assert_eq!(failed.name, "missing");
    assert_eq!(failed.kind, VariableKind::Environment);
    assert!(failed.reason.is_some());
}

#[test]
fn test_environment_value_resolves_and_is_redacted() {
    let mut env = EnvironmentManager::load(
        Some(r#"{"dev":{"base_url":"http://localhost:3000"}}"#),
        Default::default(),
    )
    .unwrap();
    env.set_active(Some("dev".to_string())).unwrap();
    let scopes = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: Some(&env),
    };
    let result = resolve("{{base_url}}/health", &scopes);
    assert_eq!(result.text, "http://localhost:3000/health");
    assert!(!result.failed());
    let entry = &result.report.entries[0];
    assert!(entry.resolved);
    assert_eq!(entry.kind, VariableKind::Environment);
    assert_eq!(entry.display_value, REDACTED);
}

#[test]
fn test_dynamic_timestamp_replaces_and_records() {
    let scopes = no_scopes();
    let result = resolve("{{$timestamp}}", &scopes);
    assert!(!result.failed());
    assert!(result.text.parse::<u64>().is_ok());
    let entry = &result.report.entries[0];
    assert_eq!(entry.kind, VariableKind::Dynamic);
    assert_eq!(entry.display_value, result.text);
}

#[test]
fn test_bad_dynamic_args_record_failure() {
    let scopes = no_scopes();
    let result = resolve("{{$randomInt}}", &scopes);
    assert!(result.failed());
    assert_eq!(result.text, "{{$randomInt}}");
    assert_eq!(
        result.report.first_failure().unwrap().kind,
        VariableKind::Dynamic
    );
}

#[test]
fn test_response_variable_resolves_as_response_kind() {
    let mut store = ResponseVariableStore::new();
    store.register_captures(
        "file-key",
        vec![zed_rest_client::variables::response_store::CaptureDef {
            name: "token".to_string(),
            path: "token".to_string(),
        }],
    );
    store
        .capture_from_response("file-key", r#"{"token":"abc123"}"#)
        .unwrap();
    let scopes = ResolutionScopes {
        response_store: Some(&store),
        file_key: Some("file-key"),
        environment: None,
    };
    let result = resolve("{{token}}", &scopes);
    assert_eq!(result.text, "abc123");
    assert!(!result.failed());
    assert_eq!(result.report.entries[0].kind, VariableKind::Response);
    assert_eq!(result.report.entries[0].display_value, "abc123");
}

#[test]
fn test_circular_reference_detected() {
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
    let result = resolve("{{a}}", &scopes);
    assert!(result.failed());
    assert!(result
        .report
        .entries
        .iter()
        .any(|e| !e.resolved && e.reason.as_deref().unwrap_or_default().contains("Circular")));
}

#[test]
fn test_nested_resolution_inside_environment_value() {
    let mut env = EnvironmentManager::load(
        Some(r#"{"dev":{"host":"localhost","base_url":"{{host}}:3000"}}"#),
        Default::default(),
    )
    .unwrap();
    env.set_active(Some("dev".to_string())).unwrap();
    let scopes = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: Some(&env),
    };
    let result = resolve("{{base_url}}", &scopes);
    assert_eq!(result.text, "localhost:3000");
    assert!(!result.failed());
}

#[test]
fn test_resolution_report_render_contains_lines() {
    let scopes = no_scopes();
    let result = resolve("{{missing}}", &scopes);
    let rendered = result.report.render();
    assert!(rendered.contains("missing"));
    assert!(rendered.contains("Variables:"));
}

#[test]
fn test_resolution_report_defaults() {
    let report: ResolutionReport = ResolutionReport::default();
    assert!(report.entries.is_empty());
    assert!(!report.failed);
}

/// T019: the rendered report mixes redacted resolved values and failure
/// reasons, never leaking raw environment values.
#[test]
fn test_report_render_redacts_environment_values() {
    let mut env = EnvironmentManager::load(
        Some(r#"{"dev":{"base_url":"http://internal:9000","token":"s3cret"}}"#),
        Default::default(),
    )
    .unwrap();
    env.set_active(Some("dev".to_string())).unwrap();
    let scopes = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: Some(&env),
    };
    let result = resolve("{{base_url}}/x {{missing}}", &scopes);
    assert!(result.failed());
    let rendered = result.report.render();
    assert!(rendered.contains("***"));
    assert!(rendered.contains("base_url"));
    assert!(rendered.contains("missing"));
    assert!(!rendered.contains("http://internal:9000"));
    assert!(!rendered.contains("s3cret"));
}

/// T020: failed entries surface as `VariableIssue`s for future diagnostics.
#[test]
fn test_report_issues_lists_failed_entries() {
    let scopes = no_scopes();
    let result = resolve("{{missing}}", &scopes);
    let issues = result.report.issues();
    assert_eq!(issues.len(), 1);
    assert!(issues[0].message.contains("missing"));
    assert_eq!(issues[0].line, None);
    assert_eq!(issues[0].col, None);
}
