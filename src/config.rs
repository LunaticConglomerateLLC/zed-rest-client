//! Configuration for the native HTTP engine and response panel.
//!
//! Provides typed runtime values derived from extension settings with safe
//! fallbacks (see `contracts/configuration.md`). Invalid or missing values
//! never error — they fall back to the documented defaults.

/// Native engine runtime configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineConfig {
    /// Request timeout in milliseconds (default `30_000`). Must be `> 0`.
    pub timeout_ms: u64,
    /// Whether to follow redirects (enabled => `FollowLimit(5)`).
    pub follow_redirects: bool,
    /// Whether to verify TLS certificates (default `true`).
    pub tls_verify: bool,
    /// Display cap for response bodies in bytes (default 10 MB).
    pub max_body_bytes: usize,
    /// Execution mode: `"native"` (default) or `"cli"` (httpYac fallback).
    pub execution_mode: ExecutionMode,
}

/// Execution mode for the HTTP engine.
///
/// `Native` uses the host-mediated `http_client::fetch()`; `Cli` falls back to
/// an external tool (httpYac), per `contracts/configuration.md` FR-002.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExecutionMode {
    /// Execute natively via the Zed host HTTP stack (default).
    #[default]
    Native,
    /// Delegate to an external CLI tool.
    Cli,
}

impl ExecutionMode {
    /// Parse a setting string into an [`ExecutionMode`], defaulting to `Native`.
    pub fn parse(value: Option<&str>) -> Self {
        match value {
            Some(v) if v.eq_ignore_ascii_case("cli") => Self::Cli,
            _ => Self::Native,
        }
    }

    /// Stable string form used by the CLI-fallback dispatch in
    /// [`crate::executor::RequestExecution::execute`].
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Cli => "cli",
        }
    }
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            timeout_ms: 30_000,
            follow_redirects: true,
            tls_verify: true,
            max_body_bytes: 10_485_760,
            execution_mode: ExecutionMode::Native,
        }
    }
}

impl EngineConfig {
    /// Assemble an `EngineConfig` from raw setting values, falling back to
    /// defaults on invalid/missing input per `contracts/configuration.md`.
    pub fn from_settings(
        timeout_ms: Option<u64>,
        follow_redirects: Option<bool>,
        tls_verify: Option<bool>,
        max_body_bytes: Option<usize>,
        execution_mode: Option<&str>,
    ) -> Self {
        let defaults = Self::default();
        let timeout_ms = timeout_ms.filter(|t| *t > 0).unwrap_or(defaults.timeout_ms);
        let max_body_bytes = max_body_bytes
            .filter(|b| *b > 0)
            .unwrap_or(defaults.max_body_bytes);

        Self {
            timeout_ms,
            follow_redirects: follow_redirects.unwrap_or(defaults.follow_redirects),
            tls_verify: tls_verify.unwrap_or(defaults.tls_verify),
            max_body_bytes,
            execution_mode: ExecutionMode::parse(execution_mode),
        }
    }
}

/// Response panel runtime configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelConfig {
    /// Whether the response panel stays open while editing the file.
    pub keep_open: bool,
    /// Display cap for response bodies in bytes.
    pub max_body_bytes: usize,
}

impl Default for PanelConfig {
    fn default() -> Self {
        Self {
            keep_open: true,
            max_body_bytes: 10_485_760,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let e = EngineConfig::default();
        assert_eq!(e.timeout_ms, 30_000);
        assert!(e.follow_redirects);
        assert!(e.tls_verify);
        assert_eq!(e.max_body_bytes, 10_485_760);
        assert_eq!(e.execution_mode, ExecutionMode::Native);
        let p = PanelConfig::default();
        assert!(p.keep_open);
        assert_eq!(p.max_body_bytes, 10_485_760);
    }

    #[test]
    fn invalid_values_fall_back_to_defaults() {
        let e = EngineConfig::from_settings(Some(0), None, None, Some(0), None);
        assert_eq!(e.timeout_ms, 30_000);
        assert_eq!(e.max_body_bytes, 10_485_760);
        assert_eq!(e.execution_mode, ExecutionMode::Native);
        let e = EngineConfig::from_settings(None, None, None, None, None);
        assert_eq!(e.timeout_ms, 30_000);
        assert!(e.follow_redirects);
        assert!(e.tls_verify);
    }

    #[test]
    fn valid_values_are_respected() {
        let e = EngineConfig::from_settings(Some(5000), Some(false), Some(false), Some(1024), None);
        assert_eq!(e.timeout_ms, 5000);
        assert!(!e.follow_redirects);
        assert!(!e.tls_verify);
        assert_eq!(e.max_body_bytes, 1024);
    }

    #[test]
    fn execution_mode_parses_matching_settings() {
        assert_eq!(ExecutionMode::default(), ExecutionMode::Native);
        assert_eq!(ExecutionMode::parse(None), ExecutionMode::Native);
        assert_eq!(ExecutionMode::parse(Some("native")), ExecutionMode::Native);
        assert_eq!(ExecutionMode::parse(Some("CLI")), ExecutionMode::Cli);
        assert_eq!(ExecutionMode::parse(Some("bogus")), ExecutionMode::Native);
        assert_eq!(ExecutionMode::Native.as_str(), "native");
        assert_eq!(ExecutionMode::Cli.as_str(), "cli");
    }
}
