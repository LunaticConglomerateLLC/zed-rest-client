//! Unit tests for environment loading and `.env` parsing (T008).
//!
//! Written test-first per the TDD mandate, driving
//! `EnvironmentManager::load` / `parse_dotenv`.

extern crate zed_rest_client;

use zed_rest_client::variables::environment::{
    load_environment_from_disk, parse_dotenv, EnvironmentManager, FileSource,
};
use zed_rest_client::variables::resolver::{resolve, ResolutionScopes};
use zed_rest_client::ExecutionError;

#[test]
fn test_load_parses_named_environments() {
    let env = EnvironmentManager::load(
        Some(r#"{"dev":{"base_url":"http://localhost:3000"},"prod":{"base_url":"https://api.example.com"}}"#),
        FileSource::EnvironmentsJson,
    )
    .unwrap();
    assert!(env.has_environments());
    assert_eq!(
        env.environment_names(),
        vec!["dev".to_string(), "prod".to_string()]
    );
    assert_eq!(env.lookup("base_url"), None);
}

#[test]
fn test_non_string_values_coerced_to_string() {
    let mut env = EnvironmentManager::load(
        Some(r#"{"dev":{"port":8080,"feature":true}}"#),
        FileSource::EnvironmentsJson,
    )
    .unwrap();
    env.set_active(Some("dev".to_string())).unwrap();
    assert_eq!(env.lookup("port"), Some("8080"));
    assert_eq!(env.lookup("feature"), Some("true"));
}

#[test]
fn test_set_active_switches_environment() {
    let mut env = EnvironmentManager::load(
        Some(r#"{"dev":{"url":"http://dev"},"prod":{"url":"http://prod"}}"#),
        FileSource::EnvironmentsJson,
    )
    .unwrap();
    env.set_active(Some("dev".to_string())).unwrap();
    assert_eq!(env.active_name(), Some("dev"));
    assert_eq!(env.lookup("url"), Some("http://dev"));

    env.set_active(Some("prod".to_string())).unwrap();
    assert_eq!(env.active_name(), Some("prod"));
    assert_eq!(env.lookup("url"), Some("http://prod"));
}

#[test]
fn test_set_active_unknown_environment_is_error() {
    let mut env =
        EnvironmentManager::load(Some(r#"{"dev":{}}"#), FileSource::EnvironmentsJson).unwrap();
    let err = env.set_active(Some("staging".to_string())).unwrap_err();
    assert!(matches!(err, ExecutionError::InvalidEnvironmentFile(_)));
}

#[test]
fn test_no_active_is_no_environment_mode() {
    let env = EnvironmentManager::load(
        Some(r#"{"dev":{"url":"http://dev"}}"#),
        FileSource::EnvironmentsJson,
    )
    .unwrap();
    assert_eq!(env.active_name(), None);
    assert_eq!(env.lookup("url"), None);
}

#[test]
fn test_missing_file_is_no_env_mode() {
    let env = EnvironmentManager::load(None, FileSource::EnvironmentsJson).unwrap();
    assert!(!env.has_environments());
    assert_eq!(env.active_name(), None);
    assert_eq!(env.file_source, FileSource::None);
}

#[test]
fn test_malformed_json_is_invalid_environment_file() {
    let err = EnvironmentManager::load(Some("not json"), FileSource::EnvironmentsJson).unwrap_err();
    assert!(matches!(err, ExecutionError::InvalidEnvironmentFile(_)));
}

#[test]
fn test_non_object_root_is_invalid() {
    let err =
        EnvironmentManager::load(Some(r#"["dev"]"#), FileSource::HttpClientEnvJson).unwrap_err();
    assert!(matches!(err, ExecutionError::InvalidEnvironmentFile(_)));
}

#[test]
fn test_environment_with_non_object_values_is_invalid() {
    let err = EnvironmentManager::load(Some(r#"{"dev":[1,2,3]}"#), FileSource::EnvironmentsJson)
        .unwrap_err();
    assert!(matches!(err, ExecutionError::InvalidEnvironmentFile(_)));
}

#[test]
fn test_dotenv_parse_supports_comments_export_and_quotes() {
    let map = parse_dotenv(
        "# comment\nSECRET_TOKEN=abc\nexport FOO=\"quoted value\"\nexport BAR='single'\nEMPTY=\n",
    );
    assert_eq!(map.get("SECRET_TOKEN").map(String::as_str), Some("abc"));
    assert_eq!(map.get("FOO").map(String::as_str), Some("quoted value"));
    assert_eq!(map.get("BAR").map(String::as_str), Some("single"));
    assert_eq!(map.get("EMPTY").map(String::as_str), Some(""));
    assert_eq!(map.get("comment"), None);
}

#[test]
fn test_dotenv_last_occurrence_wins() {
    let map = parse_dotenv("A=1\nA=2\n");
    assert_eq!(map.get("A").map(String::as_str), Some("2"));
}

#[test]
fn test_with_dotenv_attaches_values() {
    let mut map = std::collections::HashMap::new();
    map.insert("POSTGRES_HOST".to_string(), "db.local".to_string());
    let env = EnvironmentManager::new().with_dotenv(map);
    assert_eq!(env.lookup("POSTGRES_HOST"), Some("db.local"));
}

#[test]
fn test_load_from_disk_prefers_environments_json() {
    let fake = |_root: &str, filename: &str| -> Option<String> {
        match filename {
            "environments.json" => Some(r#"{"dev":{"base_url":"http://dev"}}"#.to_string()),
            "http-client.env.json" => Some(r#"{"stage":{"base_url":"http://stage"}}"#.to_string()),
            ".env" => Some("API_KEY=abc\n".to_string()),
            _ => None,
        }
    };
    let manager = load_environment_from_disk(&["/ws"], &fake).unwrap();
    assert_eq!(manager.file_source, FileSource::EnvironmentsJson);
    assert!(manager.environments.contains_key("dev"));
    assert!(!manager.environments.contains_key("stage"));
    assert_eq!(
        manager.dotenv_values().get("API_KEY").map(String::as_str),
        Some("abc")
    );
}

#[test]
fn test_load_from_disk_falls_back_to_http_client_env_json() {
    let fake = |_root: &str, filename: &str| -> Option<String> {
        match filename {
            "environments.json" => None,
            "http-client.env.json" => Some(r#"{"stage":{"base_url":"http://stage"}}"#.to_string()),
            ".env" => None,
            _ => None,
        }
    };
    let manager = load_environment_from_disk(&["/ws"], &fake).unwrap();
    assert_eq!(manager.file_source, FileSource::HttpClientEnvJson);
    assert!(manager.environments.contains_key("stage"));
}

#[test]
fn test_load_from_disk_missing_files_is_no_env_mode() {
    let fake = |_root: &str, _filename: &str| -> Option<String> { None };
    let manager = load_environment_from_disk(&["/ws"], &fake).unwrap();
    assert_eq!(manager.file_source, FileSource::None);
    assert!(!manager.has_environments());
}

#[test]
fn test_load_from_disk_malformed_file_is_invalid_environment_file() {
    let fake = |_root: &str, filename: &str| -> Option<String> {
        match filename {
            "environments.json" => Some("not json".to_string()),
            _ => None,
        }
    };
    let err = load_environment_from_disk(&["/ws"], &fake).unwrap_err();
    assert!(matches!(err, ExecutionError::InvalidEnvironmentFile(_)));
}

#[test]
fn test_load_from_disk_reload_applies_changed_file_values() {
    // T045 (convergence): re-reading the environment JSON on each dispatch must
    // surface on-disk edits without an extension reload, while preserving the
    // active-environment selection across reloads.
    let values = std::rc::Rc::new(std::cell::RefCell::new(
        r#"{"dev":{"base_url":"http://localhost:3000"}}"#.to_string(),
    ));
    let values_for_read = std::rc::Rc::clone(&values);
    let read = move |_root: &str, filename: &str| -> Option<String> {
        if filename == "environments.json" {
            Some(values_for_read.borrow().clone())
        } else {
            None
        }
    };
    let mut first = load_environment_from_disk(&["/ws"], &read).unwrap();
    first.set_active(Some("dev".to_string())).unwrap();
    assert_eq!(first.lookup("base_url"), Some("http://localhost:3000"));

    // User edits the file on disk: base_url changes for `dev`.
    *values.borrow_mut() = r#"{"dev":{"base_url":"http://localhost:9000"}}"#.to_string();
    // Reload, mimicking `environment_runtime`'s preserve-active-selection step.
    let mut second = load_environment_from_disk(&["/ws"], &read).unwrap();
    second.set_active(Some("dev".to_string())).unwrap();
    assert_eq!(
        second.lookup("base_url"),
        Some("http://localhost:9000"),
        "reload must pick up the edited value (no on-disk edits require restart)"
    );
    assert_eq!(
        second.active_name(),
        Some("dev"),
        "active selection preserved across reloads"
    );
}

#[test]
fn test_lookup_checks_active_environment_before_dotenv() {
    let mut env = EnvironmentManager::load(
        Some(r#"{"dev":{"key":"from-env"}}"#),
        FileSource::EnvironmentsJson,
    )
    .unwrap();
    env.set_active(Some("dev".to_string())).unwrap();
    let mut dotenv = std::collections::HashMap::new();
    dotenv.insert("key".to_string(), "from-dotenv".to_string());
    let env = env.with_dotenv(dotenv);
    assert_eq!(env.lookup("key"), Some("from-env"));
}

/// T039: redaction at the reporting boundary (FR-009) — environment and `.env`
/// values never leak their real text into resolutions or report output; only
/// the `***` placeholder is visible.
#[test]
fn test_report_redacts_environment_and_dotenv_values() {
    let mut env = EnvironmentManager::load(
        Some(r#"{"dev":{"db_url":"postgres://internal/app"}}"#),
        FileSource::EnvironmentsJson,
    )
    .unwrap();
    env.set_active(Some("dev".to_string())).unwrap();
    let mut dotenv = std::collections::HashMap::new();
    dotenv.insert(
        "DATABASE_URL".to_string(),
        "postgres://local/app".to_string(),
    );
    let env = env.with_dotenv(dotenv);

    let scopes = ResolutionScopes {
        response_store: None,
        file_key: None,
        environment: Some(&env),
    };
    let result = resolve("{{db_url}} {{DATABASE_URL}}", &scopes);
    assert!(!result.failed());
    // Resolution uses the real values...
    assert_eq!(result.text, "postgres://internal/app postgres://local/app");
    // ...but the rendered report never shows them.
    let rendered = result.report.render();
    assert!(rendered.contains("***"));
    assert!(!rendered.contains("postgres://internal"));
    assert!(!rendered.contains("postgres://local"));
}
