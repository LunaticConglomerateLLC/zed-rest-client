//! Named environments and `.env` handling.
//!
//! [`EnvironmentManager`] loads named environments from a workspace-root JSON
//! file (`environments.json` / `http-client.env.json`), tracks the active
//! selection (per-launch, in-memory — the 0.1.0 host API has no persistence
//! surface; see `research.md` #2), and supplies lookups for the resolver
//! (FR-001, FR-002, FR-003).

use crate::error_handler::ExecutionError;
use std::collections::HashMap;

/// Which environment file the manager was loaded from.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum FileSource {
    /// `environments.json` at the workspace root.
    EnvironmentsJson,
    /// `http-client.env.json` at the workspace root.
    HttpClientEnvJson,
    /// No environment file present ("No Environment" mode, FR-003).
    #[default]
    None,
}

impl FileSource {
    /// File name for a source, when one exists.
    pub fn filename(&self) -> Option<&'static str> {
        match self {
            FileSource::EnvironmentsJson => Some("environments.json"),
            FileSource::HttpClientEnvJson => Some("http-client.env.json"),
            FileSource::None => None,
        }
    }

    /// Whether an environment JSON file was loaded.
    pub fn has_environment_file(&self) -> bool {
        matches!(
            self,
            FileSource::EnvironmentsJson | FileSource::HttpClientEnvJson
        )
    }
}

/// A named set of key-value definitions (e.g. `dev`, `prod`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment {
    /// Environment name, e.g. `dev`.
    pub name: String,
    /// Raw (unresolved) key-value pairs.
    pub values: HashMap<String, String>,
}

/// Loads, selects, and queries named environments plus the `.env` source.
#[derive(Debug, Clone, Default)]
pub struct EnvironmentManager {
    /// All named environments from the loaded JSON file.
    pub environments: HashMap<String, Environment>,
    /// Active environment name; `None` = "No Environment" mode (FR-003).
    pub active: Option<String>,
    /// Parsed workspace `.env` values (secondary source, FR-003).
    pub dotenv_values: HashMap<String, String>,
    /// Which file was loaded.
    pub file_source: FileSource,
}

impl EnvironmentManager {
    /// Create an empty manager in "No Environment" mode.
    pub fn new() -> Self {
        Self {
            environments: HashMap::new(),
            active: None,
            dotenv_values: HashMap::new(),
            file_source: FileSource::None,
        }
    }

    /// Load environment definitions from raw JSON file text.
    ///
    /// `file_text = None` with an environment source yields an empty manager
    /// (missing file is ignored, per spec edge case). Malformed JSON yields
    /// [`ExecutionError::InvalidEnvironmentFile`], surfaced at dispatch time.
    pub fn load(file_text: Option<&str>, file_source: FileSource) -> Result<Self, ExecutionError> {
        let text = match file_text {
            Some(text) => text,
            None => return Ok(Self::new()),
        };

        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| {
            ExecutionError::InvalidEnvironmentFile(format!("could not parse JSON: {}", e))
        })?;

        let root = value.as_object().ok_or_else(|| {
            ExecutionError::InvalidEnvironmentFile(
                "environment file must be a JSON object of named environments".to_string(),
            )
        })?;

        let mut environments = HashMap::new();
        for (name, env_value) in root {
            let obj = env_value.as_object().ok_or_else(|| {
                ExecutionError::InvalidEnvironmentFile(format!(
                    "environment \"{}\" must be an object of key-value pairs",
                    name
                ))
            })?;
            let mut values = HashMap::new();
            for (key, val) in obj {
                let value = match val {
                    serde_json::Value::String(s) => s.clone(),
                    // Non-string values are coerced to their JSON rendering.
                    other => other.to_string(),
                };
                values.insert(key.clone(), value);
            }
            environments.insert(
                name.clone(),
                Environment {
                    name: name.clone(),
                    values,
                },
            );
        }

        Ok(Self {
            environments,
            active: None,
            dotenv_values: HashMap::new(),
            file_source,
        })
    }

    /// Attach parsed workspace `.env` values to this manager.
    pub fn with_dotenv(mut self, dotenv_values: HashMap<String, String>) -> Self {
        self.dotenv_values = dotenv_values;
        self
    }

    /// Activate a named environment, or `None` for "No Environment" mode.
    ///
    /// Selecting a name that does not exist in the loaded file is an error
    /// (`InvalidEnvironmentFile`), never a silent no-op.
    pub fn set_active(&mut self, name: Option<String>) -> Result<(), ExecutionError> {
        if let Some(ref name) = name {
            if !self.environments.contains_key(name) {
                return Err(ExecutionError::InvalidEnvironmentFile(format!(
                    "environment \"{}\" is not defined",
                    name
                )));
            }
        }
        self.active = name;
        Ok(())
    }

    /// Name of the active environment, if any.
    pub fn active_name(&self) -> Option<&str> {
        self.active.as_deref()
    }

    /// All named environment names, sorted for stable display.
    pub fn environment_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.environments.keys().cloned().collect();
        names.sort();
        names
    }

    /// Whether any named environments are loaded.
    pub fn has_environments(&self) -> bool {
        !self.environments.is_empty()
    }

    /// Look up a variable in the active environment first, then `.env`
    /// (lookup order within the environment scope group).
    pub fn lookup(&self, name: &str) -> Option<&str> {
        if let Some(active) = &self.active {
            if let Some(env) = self.environments.get(active) {
                if let Some(value) = env.values.get(name) {
                    return Some(value);
                }
            }
        }
        self.dotenv_values.get(name).map(String::as_str)
    }

    /// Look up a variable only in the workspace `.env` values.
    pub fn lookup_dotenv(&self, name: &str) -> Option<&str> {
        self.dotenv_values.get(name).map(String::as_str)
    }

    /// Borrow the parsed `.env` values (used by `$dotenv` generation).
    pub fn dotenv_values(&self) -> &HashMap<String, String> {
        &self.dotenv_values
    }
}

/// Load the environment configuration for a workspace.
///
/// Checks the workspace root for `environments.json` first, then
/// `http-client.env.json`, and finally `.env`. Missing files yield
/// "No Environment" mode (FR-003); `.env` values are always attached when
/// present. Only the first environment JSON file found is used.
///
/// The file-access seam (`read`) decouples this from the host I/O so it can be
/// tested without a real disk: `read(root, filename)` returns the raw file
/// text, or `None` when the file does not exist.
pub fn load_environment_from_disk(
    roots: &[&str],
    read: &dyn Fn(&str, &str) -> Option<String>,
) -> Result<EnvironmentManager, ExecutionError> {
    let file_text = |filename: &str| -> Option<String> {
        let mut result = None;
        for root in roots {
            if let Some(text) = read(root, filename) {
                result = Some(text);
                break;
            }
        }
        result
    };

    let env_source = ["environments.json", "http-client.env.json"];
    let mut manager = EnvironmentManager::new();
    let mut env_loaded = false;
    for filename in env_source {
        if let Some(text) = file_text(filename) {
            let source = match filename {
                "environments.json" => FileSource::EnvironmentsJson,
                _ => FileSource::HttpClientEnvJson,
            };
            manager = EnvironmentManager::load(Some(&text), source)?;
            env_loaded = true;
            break;
        }
    }
    if !env_loaded {
        // No env JSON file: keep "No Environment" mode, but still attach .env.
        manager.file_source = FileSource::None;
    }

    if let Some(dotenv_text) = file_text(".env") {
        manager.dotenv_values = parse_dotenv(&dotenv_text);
    }

    Ok(manager)
}

/// Parse `.env` contents (`KEY=VALUE` lines, `#` comments, optional quotes).
///
/// Empty or comment-only lines are ignored; the last occurrence of a key wins.
pub fn parse_dotenv(contents: &str) -> HashMap<String, String> {
    let mut values = HashMap::new();
    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        // Export prefix is stripped.
        let trimmed = trimmed.strip_prefix("export ").unwrap_or(trimmed).trim();
        match trimmed.split_once('=') {
            Some((key, value)) => {
                let key = key.trim().to_string();
                if key.is_empty() {
                    continue;
                }
                values.insert(key, unquote(value.trim()).to_string());
            }
            None => continue,
        }
    }
    values
}

/// Strip surrounding quotes and inline `#` comments from a `.env` value.
fn unquote(value: &str) -> &str {
    let bytes = value.as_bytes();
    if bytes.len() >= 2 {
        let (open, close) = (bytes[0], bytes[bytes.len() - 1]);
        if (open == b'"' && close == b'"') || (open == b'\'' && close == b'\'') {
            return &value[1..value.len() - 1];
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dotenv_lines() {
        let map =
            parse_dotenv("# comment\nSECRET_TOKEN=abc\nexport FOO=\"quoted value\"\nEMPTY=\n");
        assert_eq!(map.get("SECRET_TOKEN").map(String::as_str), Some("abc"));
        assert_eq!(map.get("FOO").map(String::as_str), Some("quoted value"));
        assert_eq!(map.get("EMPTY").map(String::as_str), Some(""));
    }

    #[test]
    fn parse_dotenv_ignores_malformed_lines() {
        let map = parse_dotenv("JUST_TEXT\n   \n=novalue\n#comment\nA=1\nA=2\n");
        assert_eq!(map.get("JUST_TEXT"), None);
        assert_eq!(map.get("A").map(String::as_str), Some("2"));
    }

    #[test]
    fn load_parses_named_environments() {
        let json = r#"{"dev": {"base_url": "http://localhost:3000"}, "prod": {"base_url": "https://api.example.com"}}"#;
        let manager = EnvironmentManager::load(Some(json), FileSource::EnvironmentsJson).unwrap();
        assert_eq!(manager.environments.len(), 2);
        assert_eq!(
            manager
                .environments
                .get("dev")
                .unwrap()
                .values
                .get("base_url")
                .map(String::as_str),
            Some("http://localhost:3000")
        );
        assert!(manager.active_name().is_none());
    }

    #[test]
    fn load_missing_file_is_no_env_mode() {
        let manager = EnvironmentManager::load(None, FileSource::EnvironmentsJson).unwrap();
        assert!(!manager.has_environments());
        assert!(manager.environment_names().is_empty());
    }

    #[test]
    fn load_malformed_json_is_invalid_environment_file() {
        let err =
            EnvironmentManager::load(Some("{ not json"), FileSource::EnvironmentsJson).unwrap_err();
        match err {
            ExecutionError::InvalidEnvironmentFile(_) => {}
            other => panic!("expected InvalidEnvironmentFile, got {:?}", other),
        }
    }

    #[test]
    fn set_active_validates_name() {
        let json = r#"{"dev": {}}"#;
        let mut manager =
            EnvironmentManager::load(Some(json), FileSource::EnvironmentsJson).unwrap();
        manager.set_active(Some("dev".to_string())).unwrap();
        assert_eq!(manager.active_name(), Some("dev"));
        let err = manager.set_active(Some("missing".to_string())).unwrap_err();
        match err {
            ExecutionError::InvalidEnvironmentFile(_) => {}
            other => panic!("expected InvalidEnvironmentFile, got {:?}", other),
        }
        manager.set_active(None).unwrap();
        assert_eq!(manager.active_name(), None);
    }

    #[test]
    fn lookup_checks_active_then_dotenv() {
        let json = r#"{"dev": {"token": "env-token"}}"#;
        let mut dotenv = HashMap::new();
        dotenv.insert("token".to_string(), "dotenv-token".to_string());
        dotenv.insert("only_dotenv".to_string(), "dotenv-value".to_string());
        let mut manager = EnvironmentManager::load(Some(json), FileSource::EnvironmentsJson)
            .unwrap()
            .with_dotenv(dotenv);
        manager.set_active(Some("dev".to_string())).unwrap();

        assert_eq!(manager.lookup("token"), Some("env-token"));
        assert_eq!(manager.lookup("only_dotenv"), Some("dotenv-value"));
        assert_eq!(manager.lookup("missing"), None);
    }
}
