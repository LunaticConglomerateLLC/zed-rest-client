//! Unit tests for extension entry point and command registration
//!
//! This module contains test-first tests for the main extension setup.
//! Tests are written following the Red-Green-Refactor TDD cycle.

extern crate zed_rest_client;

use zed_rest_client::variables::environment::load_environment_from_disk;
use zed_rest_client::FileContext;

/// Load the environment matrix used by the `set-environment` command test,
/// with (A) a discrete-load helper shared across tests.
fn load_env(names: &[&str]) -> zed_rest_client::variables::environment::EnvironmentManager {
    let mut json = String::from("{");
    for (i, name) in names.iter().enumerate() {
        if i > 0 {
            json.push(',');
        }
        json.push_str(&format!(
            r#""{}": {{ "base_url": "http://{}.dev" }}"#,
            name, name
        ));
    }
    json.push('}');
    let fake = |_root: &str, filename: &str| -> Option<String> {
        match filename {
            "environments.json" => Some(json.clone()),
            _ => None,
        }
    };
    load_environment_from_disk(&["/ws"], &fake).unwrap()
}

/// Test that the extension struct can be instantiated
#[test]
fn test_extension_command_registration() {
    let ctx = FileContext::new(
        "/test.http".to_string(),
        String::new(),
        "http".to_string(),
        vec![],
    );
    assert_eq!(ctx.language, "http");
    assert_eq!(ctx.path, "/test.http");
}

/// Test "Send Request" command yields no-requests message for empty file
#[test]
fn test_send_request_command_registered() {
    let content = String::new();
    let ctx = FileContext::from_content("/empty.http".to_string(), content, "http".to_string());
    assert!(ctx.requests.is_empty());
}

/// Test extension initialization produces working FileContext
#[test]
fn test_extension_initialization() {
    let content = "GET https://api.example.com/users HTTP/1.1\n";
    let ctx = FileContext::from_content(
        "/test.http".to_string(),
        content.to_string(),
        "http".to_string(),
    );
    assert_eq!(ctx.requests.len(), 1);
    assert_eq!(ctx.requests[0].url, "https://api.example.com/users");
}

/// Test the `set-environment` slash command wiring: activating a selected
/// environment name switches the manager and the active name is exposed for
/// the status-bar indicator (US1 AS1/AS2).
#[test]
fn test_set_environment_activation_switches_active_name() {
    let mut env = load_env(&["dev", "prod"]);
    assert_eq!(env.active_name(), None);

    env.set_active(Some("dev".to_string())).unwrap();
    assert_eq!(env.active_name(), Some("dev"));

    env.set_active(Some("prod".to_string())).unwrap();
    assert_eq!(env.active_name(), Some("prod"));
}

/// `Set Environment` with no selection lists the named environments and
/// marks the active one; selecting an unknown name errors (US1 AS3).
#[test]
fn test_set_environment_lists_names_and_validates_selection() {
    let mut env = load_env(&["dev", "prod"]);
    env.set_active(Some("prod".to_string())).unwrap();

    let names = env.environment_names();
    assert_eq!(names.len(), 2);
    assert!(names.iter().any(|n| *n == "prod"));

    let err = env.set_active(Some("staging".to_string())).unwrap_err();
    assert!(matches!(
        err,
        zed_rest_client::ExecutionError::InvalidEnvironmentFile(_)
    ));
}
