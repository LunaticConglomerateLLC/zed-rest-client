//! AWS credential resolution (contracts/aws-sigv4.md): inline request
//! variables → `AWS_*` process environment → `~/.aws/credentials` INI file.
//!
//! The fixed chain (FR-007) is exercised in `tests/unit/auth_aws_credentials_test.rs`;
//! the environment and home-directory inputs are injected so the chain is
//! fully testable without mutating the real process environment.

use crate::error_handler::ExecutionError;

/// Where a resolved [`AwsCredentials`] value came from. Drives the
/// "all sources attempted" message on failure and enables redaction and
/// diagnostics without logging key material.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialSource {
    /// Resolved from `{{aws_access_key_id}}`-style request variables.
    Inline,
    /// Resolved from `AWS_ACCESS_KEY_ID`/`AWS_SECRET_ACCESS_KEY` process env.
    Environment,
    /// Resolved from a `[profile]` section of `~/.aws/credentials`.
    CredentialFile { profile: String },
}

impl CredentialSource {
    /// Human-readable source label used in the blocked-execution message.
    pub fn label(&self) -> String {
        match self {
            CredentialSource::Inline => "inline".to_string(),
            CredentialSource::Environment => "environment".to_string(),
            CredentialSource::CredentialFile { profile } => {
                format!("~/.aws/credentials[{profile}]")
            }
        }
    }
}

/// Credentials resolved from the inline request-variable source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineAwsCredentials {
    pub access_key_id: String,
    pub secret_access_key: String,
    pub session_token: Option<String>,
}

/// A fully resolved credential set ready for signing (data-model §4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AwsCredentials {
    pub access_key_id: String,
    pub secret_access_key: String,
    pub session_token: Option<String>,
    pub region: String,
    pub service: String,
    pub source: CredentialSource,
}

fn no_credentials_error(profile_label: &str) -> ExecutionError {
    ExecutionError::AwsCredentialError(format!(
        "No AWS credentials resolvable (tried: inline, environment, {profile_label})."
    ))
}

fn region_missing_error() -> ExecutionError {
    ExecutionError::AwsCredentialError(
        "No AWS region resolvable (tried: directive, AWS_REGION, AWS_DEFAULT_REGION).".to_string(),
    )
}

fn effective_region(
    region: Option<String>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    region
        .filter(|r| !r.trim().is_empty())
        .or_else(|| env("AWS_REGION"))
        .or_else(|| env("AWS_DEFAULT_REGION"))
        .map(|r| r.trim().to_ascii_lowercase())
}

/// Parse the INI `~/.aws/credentials` shape for the requested profile.
///
/// Sections are `[profile]` lines; entries are `aws_access_key_id`,
/// `aws_secret_access_key`, `aws_session_token` in `key = value` or
/// `key: value` form. Unknown keys are tolerated. Returns
/// `(access_key_id, secret_access_key, session_token)`.
fn parse_credentials_file(
    path: &str,
    content: &str,
    profile: &str,
) -> Result<(String, String, Option<String>), ExecutionError> {
    let mut access_key: Option<String> = None;
    let mut secret: Option<String> = None;
    let mut session: Option<String> = None;
    let mut in_profile = false;
    let mut found_profile = false;

    for (index, raw) in content.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = line[1..line.len() - 1].trim();
            in_profile = section == profile;
            found_profile |= in_profile;
            continue;
        }
        let Some((key, value)) = line.split_once('=').or_else(|| line.split_once(':')) else {
            return Err(ExecutionError::AwsCredentialError(format!(
                "Malformed AWS credentials file at \"{path}\": line {} is not a profile or key=value entry.",
                index + 1
            )));
        };
        if !in_profile {
            continue;
        }
        match key.trim().to_ascii_lowercase().as_str() {
            "aws_access_key_id" => access_key = Some(value.trim().to_string()),
            "aws_secret_access_key" => secret = Some(value.trim().to_string()),
            "aws_session_token" => session = Some(value.trim().to_string()),
            _ => {}
        }
    }

    if !found_profile {
        return Err(ExecutionError::AwsCredentialError(format!(
            "AWS profile \"{profile}\" not found in {path}."
        )));
    }

    match (access_key, secret) {
        (Some(access_key), Some(secret)) => Ok((access_key, secret, session)),
        _ => Err(ExecutionError::AwsCredentialError(format!(
            "Malformed AWS credentials file at \"{path}\": profile \"{profile}\" is missing aws_access_key_id/aws_secret_access_key."
        ))),
    }
}

/// Resolve credentials through the fixed chain (FR-007).
///
/// - `inline`: credentials already resolved from request variables.
/// - `region`: the directive region (falls back to `AWS_REGION`/`AWS_DEFAULT_REGION`).
/// - `service`: the directive service (lowercased).
/// - `profile`: optional `[profile]` selection for the shared file.
/// - `env`: environment lookup (injected for tests).
/// - `home`: home directory used to locate `~/.aws/credentials` (injected for
///   tests; `None` when the environment exposes no home directory).
pub fn resolve_credentials(
    inline: Option<InlineAwsCredentials>,
    region: Option<String>,
    service: String,
    profile: Option<String>,
    env: &dyn Fn(&str) -> Option<String>,
    home: Option<&str>,
) -> Result<AwsCredentials, ExecutionError> {
    let service = service.to_ascii_lowercase();
    let profile_name = profile
        .or_else(|| env("AWS_PROFILE"))
        .unwrap_or_else(|| "default".to_string());

    if let Some(creds) = inline {
        return Ok(AwsCredentials {
            access_key_id: creds.access_key_id,
            secret_access_key: creds.secret_access_key,
            session_token: creds.session_token,
            region: effective_region(region, env).ok_or_else(region_missing_error)?,
            service,
            source: CredentialSource::Inline,
        });
    }

    let env_access_key = env("AWS_ACCESS_KEY_ID");
    let env_secret = env("AWS_SECRET_ACCESS_KEY");
    if let (Some(access_key_id), Some(secret_access_key)) = (env_access_key, env_secret) {
        return Ok(AwsCredentials {
            access_key_id,
            secret_access_key,
            session_token: env("AWS_SESSION_TOKEN"),
            region: effective_region(region, env).ok_or_else(region_missing_error)?,
            service,
            source: CredentialSource::Environment,
        });
    }

    let Some(home) = home.filter(|h| !h.trim().is_empty()) else {
        return Err(no_credentials_error(&format!(
            "~/.aws/credentials[{profile_name}]"
        )));
    };
    let path = format!("{}/.aws/credentials", home.trim_end_matches('/'));
    let content = match std::fs::read_to_string(&path) {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(no_credentials_error(&format!(
                "~/.aws/credentials[{profile_name}]"
            )));
        }
        Err(e) => {
            return Err(ExecutionError::AwsCredentialError(format!(
                "Malformed AWS credentials file at \"{path}\": {e}."
            )));
        }
    };

    let (access_key_id, secret_access_key, session_token) =
        parse_credentials_file(&path, &content, &profile_name)?;

    Ok(AwsCredentials {
        access_key_id,
        secret_access_key,
        session_token,
        region: effective_region(region, env).ok_or_else(region_missing_error)?,
        service,
        source: CredentialSource::CredentialFile {
            profile: profile_name,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env_from(map: &HashMap<String, String>) -> impl Fn(&str) -> Option<String> + '_ {
        move |key| map.get(key).cloned()
    }

    fn write_home(credentials: &str) -> String {
        let dir = std::env::temp_dir().join(format!(
            "zed-rest-client-aws-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join(".aws")).unwrap();
        std::fs::write(dir.join(".aws/credentials"), credentials).unwrap();
        dir.to_string_lossy().to_string()
    }

    #[test]
    fn inline_source_wins_over_everything() {
        let env = HashMap::new();
        let creds = resolve_credentials(
            Some(InlineAwsCredentials {
                access_key_id: "AKIAINLINE".to_string(),
                secret_access_key: "inline-secret".to_string(),
                session_token: Some("inline-token".to_string()),
            }),
            Some("eu-west-1".to_string()),
            "s3".to_string(),
            None,
            &env_from(&env),
            None,
        )
        .unwrap();
        assert_eq!(creds.access_key_id, "AKIAINLINE");
        assert_eq!(creds.region, "eu-west-1");
        assert_eq!(creds.service, "s3");
        assert_eq!(creds.source, CredentialSource::Inline);
    }

    #[test]
    fn environment_source_used_when_no_inline() {
        let env = HashMap::from([
            ("AWS_ACCESS_KEY_ID".to_string(), "AKIAENV".to_string()),
            (
                "AWS_SECRET_ACCESS_KEY".to_string(),
                "env-secret".to_string(),
            ),
        ]);
        let creds = resolve_credentials(
            None,
            Some("us-east-1".to_string()),
            "execute-api".to_string(),
            None,
            &env_from(&env),
            None,
        )
        .unwrap();
        assert_eq!(creds.access_key_id, "AKIAENV");
        assert_eq!(creds.service, "execute-api");
        assert_eq!(creds.source, CredentialSource::Environment);
        assert!(creds.session_token.is_none());
    }

    #[test]
    fn environment_session_token_is_captured() {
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
            Some("us-east-1".to_string()),
            "s3".to_string(),
            None,
            &env_from(&env),
            None,
        )
        .unwrap();
        assert_eq!(creds.session_token.as_deref(), Some("env-token"));
        assert_eq!(creds.region, "us-east-1");
        assert_eq!(creds.service, "s3");
    }

    #[test]
    fn region_falls_back_to_aws_default_region() {
        let env = HashMap::from([(
            "AWS_DEFAULT_REGION".to_string(),
            "ap-southeast-2".to_string(),
        )]);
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
        assert_eq!(creds.region, "ap-southeast-2");
    }

    #[test]
    fn file_source_with_default_profile() {
        let home = write_home(
            "[default]\naws_access_key_id = AKIAFILE\naws_secret_access_key = file-secret\n",
        );
        let creds = resolve_credentials(
            None,
            Some("us-west-2".to_string()),
            "dynamodb".to_string(),
            None,
            &env_from(&HashMap::new()),
            Some(&home),
        )
        .unwrap();
        assert_eq!(creds.access_key_id, "AKIAFILE");
        assert_eq!(creds.service, "dynamodb");
        assert_eq!(
            creds.source,
            CredentialSource::CredentialFile {
                profile: "default".to_string()
            }
        );
        std::fs::remove_dir_all(&home).ok();
    }

    #[test]
    fn file_source_profile_selection_and_session_token() {
        let home = write_home(
            "[default]\naws_access_key_id = AKIADEFAULT\naws_secret_access_key = d-secret\n[prod]\naws_access_key_id = AKIAPROD\naws_secret_access_key = p-secret\naws_session_token = p-token\n",
        );
        let creds = resolve_credentials(
            None,
            Some("us-east-1".to_string()),
            "s3".to_string(),
            Some("prod".to_string()),
            &env_from(&HashMap::new()),
            Some(&home),
        )
        .unwrap();
        assert_eq!(creds.access_key_id, "AKIAPROD");
        assert_eq!(creds.session_token.as_deref(), Some("p-token"));
        std::fs::remove_dir_all(&home).ok();
    }

    #[test]
    fn profile_not_found_errors_with_path() {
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
        assert!(msg.contains(".aws/credentials"));
        std::fs::remove_dir_all(&home).ok();
    }

    #[test]
    fn malformed_file_reports_line() {
        let home = write_home(
            "[default]\ngarbage line without separator\naws_access_key_id = AKIA\naws_secret_access_key = sk\n",
        );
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
        assert!(msg.contains("is not a profile or key=value"));
        std::fs::remove_dir_all(&home).ok();
    }

    #[test]
    fn no_sources_at_all_lists_attempted_sources() {
        let env = HashMap::new();
        let err = resolve_credentials(
            None,
            Some("us-east-1".to_string()),
            "s3".to_string(),
            None,
            &env_from(&env),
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
    fn missing_file_falls_through_to_no_credentials_error() {
        let home = std::env::temp_dir().to_string_lossy().to_string();
        let err = resolve_credentials(
            None,
            Some("us-east-1".to_string()),
            "s3".to_string(),
            None,
            &env_from(&HashMap::new()),
            Some(&home),
        )
        .unwrap_err();
        assert!(err.to_string().contains("No AWS credentials resolvable"));
    }
}
