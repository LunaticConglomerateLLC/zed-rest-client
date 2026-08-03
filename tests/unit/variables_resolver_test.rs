//! Unit tests for the variables resolver (T005/T006/T007).
//!
//! Written test-first per the TDD mandate: these tests drive the resolver's
//! tokenizer, precedence chain, redaction and report shape.

extern crate zed_rest_client;

use zed_rest_client::variables::environment::EnvironmentManager;
use zed_rest_client::variables::resolver::{
    resolve, ResolutionEntry, ResolutionReport, ResolutionScopes, VariableKind, REDACTED,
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

/// T042: an empty report renders nothing (coverage of the early return).
#[test]
fn test_empty_report_renders_nothing() {
    assert!(ResolutionReport::default().render().is_empty());
}

/// T042: deep nesting beyond `DEPTH_CAP` fails rather than recursing forever.
#[test]
fn test_depth_cap_records_failure() {
    let mut pairs = String::new();
    for i in 1..=12 {
        pairs.push_str(&format!("\"k{}\": \"{{{{k{}}}}}\", ", i, i + 1));
    }
    pairs.push_str("\"k13\": \"end\"");
    let json = format!("{{\"dev\":{{{}}}}}", pairs);
    let mut env = EnvironmentManager::load(Some(&json), Default::default()).unwrap();
    env.set_active(Some("dev".to_string())).unwrap();
    let scopes = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: Some(&env),
    };
    let result = resolve("{{k1}}", &scopes);
    assert!(result.failed());
    assert!(result
        .report
        .entries
        .iter()
        .any(|e| !e.resolved && e.name == "<nested>"));
    assert!(result
        .report
        .first_failure()
        .map(|e| e
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("exceeded depth"))
        .unwrap_or(false));
}

/// T042: process-environment variables resolve as the final precedence scope.
#[test]
fn test_process_env_resolves_and_is_redacted() {
    let path = match std::env::var_os("PATH") {
        Some(path) => path,
        None => return,
    };
    let scopes = no_scopes();
    let result = resolve("{{PATH}}", &scopes);
    assert!(!result.failed());
    assert_eq!(result.text, path.to_string_lossy());
    let entry = &result.report.entries[0];
    assert_eq!(entry.kind, VariableKind::ProcessEnv);
    assert_eq!(entry.display_value, REDACTED);
    assert!(result.report.render().contains("process"));
}

/// T042: `render()` shows every kind label (Response/Dynamic/Environment/Dotenv/Process).
#[test]
fn test_render_shows_all_kinds_labels() {
    let kinds = [
        VariableKind::Response,
        VariableKind::Dynamic,
        VariableKind::Environment,
        VariableKind::Dotenv,
        VariableKind::ProcessEnv,
    ];
    let entries = kinds
        .into_iter()
        .enumerate()
        .map(|(i, kind)| ResolutionEntry {
            name: format!("var{}", i),
            kind,
            resolved: true,
            display_value: "x".to_string(),
            reason: None,
            line: None,
            col: None,
        })
        .collect();
    let report = ResolutionReport {
        entries,
        failed: false,
    };
    let rendered = report.render();
    assert!(rendered.contains("response"));
    assert!(rendered.contains("dynamic"));
    assert!(rendered.contains("environment"));
    assert!(rendered.contains("dotenv"));
    assert!(rendered.contains("process"));
}

/// T042: an issue without a stored reason uses the fallback message.
#[test]
fn test_issues_fallback_message_without_reason() {
    let entry = ResolutionEntry::new_failed("x".to_string(), VariableKind::Environment, None);
    let report = ResolutionReport {
        entries: vec![entry],
        failed: true,
    };
    let issues = report.issues();
    assert_eq!(issues.len(), 1);
    assert!(issues[0].message.contains("failed to resolve"));
    assert_eq!(issues[0].line, None);
    assert_eq!(issues[0].col, None);
}

/// T042: an unclosed `{{` is left untouched (no false failure).
#[test]
fn test_unclosed_placeholder_passes_through() {
    let input = "prefix {{oops no closing";
    let scopes = no_scopes();
    let result = resolve(input, &scopes);
    assert_eq!(result.text, input);
    assert!(!result.failed());
}
