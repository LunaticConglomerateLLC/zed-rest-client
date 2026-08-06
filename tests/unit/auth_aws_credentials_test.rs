//! Unit tests for the AWS credential resolution chain (T022).
//!
//! The chain is exercised with injected environment and home-directory
//! functions so it is fully deterministic and never touches the real
//! process environment (FR-007).

use std::collections::HashMap;

use zed_rest_client::auth::aws_credentials::{
    resolve_credentials, CredentialSource, InlineAwsCredentials,
};

fn env_from(map: &HashMap<String, String>) -> impl Fn(&str) -> Option<String> + '_ {
    move |key| map.get(key).cloned()
}

static DIR_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn write_home(credentials: &str) -> String {
    let unique = DIR_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "zed-rest-client-aws-test-{}-{unique}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join(".aws")).unwrap();
    std::fs::write(dir.join(".aws/credentials"), credentials).unwrap();
    dir.to_string_lossy().to_string()
}

#[test]
fn inline_credentials_win_over_env_and_file() {
    let home =
        write_home("[default]\naws_access_key_id = AKIAFILE\naws_secret_access_key = f-secret\n");
    let env = HashMap::from([
        ("AWS_ACCESS_KEY_ID".to_string(), "AKIAENV".to_string()),
        ("AWS_SECRET_ACCESS_KEY".to_string(), "e-secret".to_string()),
    ]);
    let creds = resolve_credentials(
        Some(InlineAwsCredentials {
            access_key_id: "AKIAINLINE".to_string(),
            secret_access_key: "inline-secret".to_string(),
            session_token: Some("inline-token".to_string()),
        }),
        Some("eu-central-1".to_string()),
        "s3".to_string(),
        None,
        &env_from(&env),
        Some(&home),
    )
    .unwrap();
    assert_eq!(creds.access_key_id, "AKIAINLINE");
    assert_eq!(creds.secret_access_key, "inline-secret");
    assert_eq!(creds.session_token.as_deref(), Some("inline-token"));
    assert_eq!(creds.region, "eu-central-1");
    assert_eq!(creds.service, "s3");
    assert_eq!(creds.source, CredentialSource::Inline);
    std::fs::remove_dir_all(&home).ok();
}

#[test]
fn environment_credentials_used_when_no_inline() {
    let env = HashMap::from([
        ("AWS_ACCESS_KEY_ID".to_string(), "AKIAENV".to_string()),
        (
            "AWS_SECRET_ACCESS_KEY".to_string(),
            "env-secret".to_string(),
        ),
        ("AWS_SESSION_TOKEN".to_string(), "env-token".to_string()),
    ]);
    let creds = resolve_credentials(
        None,
        Some("us-west-1".to_string()),
        "execute-api".to_string(),
        None,
        &env_from(&env),
        None,
    )
    .unwrap();
    assert_eq!(creds.access_key_id, "AKIAENV");
    assert_eq!(creds.session_token.as_deref(), Some("env-token"));
    assert_eq!(creds.service, "execute-api");
    assert_eq!(creds.source, CredentialSource::Environment);
}

#[test]
fn aws_profile_env_selects_profile_in_file() {
    let home = write_home(
        "[default]\naws_access_key_id = AKIADEFAULT\naws_secret_access_key = d-secret\n[staging]\naws_access_key_id = AKIASTAGING\naws_secret_access_key = s-secret\naws_session_token = s-token\n",
    );
    let env = HashMap::from([("AWS_PROFILE".to_string(), "staging".to_string())]);
    let creds = resolve_credentials(
        None,
        Some("us-east-2".to_string()),
        "dynamodb".to_string(),
        None,
        &env_from(&env),
        Some(&home),
    )
    .unwrap();
    assert_eq!(creds.access_key_id, "AKIASTAGING");
    assert_eq!(creds.session_token.as_deref(), Some("s-token"));
    assert_eq!(
        creds.source,
        CredentialSource::CredentialFile {
            profile: "staging".to_string()
        }
    );
    std::fs::remove_dir_all(&home).ok();
}

#[test]
fn directive_profile_overrides_aws_profile() {
    let home = write_home(
        "[default]\naws_access_key_id = AKIADEFAULT\naws_secret_access_key = d-secret\n[prod]\naws_access_key_id = AKIAPROD\naws_secret_access_key = p-secret\n",
    );
    let env = HashMap::from([("AWS_PROFILE".to_string(), "default".to_string())]);
    let creds = resolve_credentials(
        None,
        Some("us-east-1".to_string()),
        "s3".to_string(),
        Some("prod".to_string()),
        &env_from(&env),
        Some(&home),
    )
    .unwrap();
    assert_eq!(creds.access_key_id, "AKIAPROD");
    std::fs::remove_dir_all(&home).ok();
}

#[test]
fn default_profile_used_when_none_specified() {
    let home =
        write_home("[default]\naws_access_key_id = AKIAFILE\naws_secret_access_key = f-secret\n");
    let creds = resolve_credentials(
        None,
        Some("us-east-1".to_string()),
        "s3".to_string(),
        None,
        &env_from(&HashMap::new()),
        Some(&home),
    )
    .unwrap();
    assert_eq!(creds.access_key_id, "AKIAFILE");
    assert_eq!(
        creds.source,
        CredentialSource::CredentialFile {
            profile: "default".to_string()
        }
    );
    std::fs::remove_dir_all(&home).ok();
}

#[test]
fn missing_profile_reports_profile_and_path() {
    let home = write_home("[other]\naws_access_key_id = AKIA\naws_secret_access_key = sk\n");
    let err = resolve_credentials(
        None,
        Some("us-east-1".to_string()),
        "s3".to_string(),
        Some("missing".to_string()),
        &env_from(&HashMap::new()),
        Some(&home),
    )
    .unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("AWS profile \"missing\" not found"));
    assert!(msg.contains(".aws/credentials"), "unexpected: {msg}");
    std::fs::remove_dir_all(&home).ok();
}

#[test]
fn malformed_file_reports_line_detail() {
    let home = write_home("[default]\ngarbage line without separator\naws_access_key_id = AKIA\naws_secret_access_key = sk\n");
    let err = resolve_credentials(
        None,
        Some("us-east-1".to_string()),
        "s3".to_string(),
        None,
        &env_from(&HashMap::new()),
        Some(&home),
    )
    .unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("Malformed AWS credentials file"));
    assert!(msg.contains("not a profile or key=value"));
    std::fs::remove_dir_all(&home).ok();
}

#[test]
fn blocked_execution_when_no_source_resolves() {
    let err = resolve_credentials(
        None,
        Some("us-east-1".to_string()),
        "s3".to_string(),
        None,
        &env_from(&HashMap::new()),
        None,
    )
    .unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("No AWS credentials resolvable (tried: inline, environment, ~/.aws/credentials[default])."),
        "unexpected message: {msg}"
    );
}

#[test]
fn region_falls_back_to_aws_region_and_default_region() {
    let env = HashMap::from([("AWS_REGION".to_string(), "ca-central-1".to_string())]);
    let creds = resolve_credentials(
        Some(InlineAwsCredentials {
            access_key_id: "AKIA".to_string(),
            secret_access_key: "sk".to_string(),
            session_token: None,
        }),
        None,
        "s3".to_string(),
        None,
        &env_from(&env),
        None,
    )
    .unwrap();
    assert_eq!(creds.region, "ca-central-1");

    let env = HashMap::from([("AWS_DEFAULT_REGION".to_string(), "eu-west-2".to_string())]);
    let creds = resolve_credentials(
        Some(InlineAwsCredentials {
            access_key_id: "AKIA".to_string(),
            secret_access_key: "sk".to_string(),
            session_token: None,
        }),
        None,
        "s3".to_string(),
        None,
        &env_from(&env),
        None,
    )
    .unwrap();
    assert_eq!(creds.region, "eu-west-2");
}

#[test]
fn no_region_at_all_is_a_clear_error() {
    let err = resolve_credentials(
        Some(InlineAwsCredentials {
            access_key_id: "AKIA".to_string(),
            secret_access_key: "sk".to_string(),
            session_token: None,
        }),
        None,
        "s3".to_string(),
        None,
        &env_from(&HashMap::new()),
        None,
    )
    .unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("No AWS region resolvable"));
}
