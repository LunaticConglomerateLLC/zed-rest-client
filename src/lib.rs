//! Zed REST Client Extension
//!
//! This extension enables developers to execute HTTP requests directly from `.http` and `.rest` files
//! by parsing request blocks, delegating execution to external HTTP tools (httpYac/kulala_cli),
//! and displaying responses in the terminal panel.
//!
//! # Architecture
//!
//! The extension is organized into several modules:
//! - [`request_parser`]: Parses HTTP request blocks from `.http`/`.rest` files
//! - [`http`]: Native HTTP execution engine (host-mediated `http_client::fetch()`)
//! - [`panel`]: Response viewer (renderer, session state)
//! - [`executor`]: Request execution wrapper
//! - [`config`]: Runtime settings with safe defaults
//! - [`response_formatter`]: Formats HTTP responses for terminal display
//! - [`error_handler`]: Provides error types and error message formatting
//! - [`variables`] engine (environments, dynamic values, response capture, `@auth` directives)
//! # Usage
//!
//! Users can execute HTTP requests by:
//! 1. Opening or creating a `.http` or `.rest` file
//! 2. Writing HTTP requests using standard HTTP request format
//! 3. Placing the cursor on a request line
//! 4. Invoking the "Send Request" command
//! 5. Viewing the response in the terminal panel

#![deny(clippy::all)]

pub mod auth;
mod config;
mod error_handler;
mod executor;
pub mod http;
mod panel;
mod request_parser;
mod response_formatter;
pub mod variables;

use crate::variables::resolver::ResolutionScopes;
use std::ops::Deref;
use zed_extension_api as zed;

// Re-export main types for external use if needed
pub use auth::{AuthPreparation, AuthProvider, CredentialRedactor};
pub use config::{EngineConfig, ExecutionMode, PanelConfig};
pub use error_handler::{ExecutionError, RequestParseError};
pub use executor::{resolve_request, RequestExecution};
pub use http::client::NativeHttpRequest;
pub use http::error::classify;
pub use panel::renderer::{HttpResponseBodyKind, PanelRenderOptions};
pub use panel::session::ResponsePanelSession;

/// ANSI-highlight a JSON body (used by the panel and unit-referenced by tests).
#[doc(hidden)]
pub fn highlight_json(input: &str) -> String {
    panel::renderer::highlight_json(input)
}

/// ANSI-highlight an XML body.
#[doc(hidden)]
pub fn highlight_xml(input: &str) -> String {
    panel::renderer::highlight_xml(input)
}

/// ANSI-highlight an HTML body.
#[doc(hidden)]
pub fn highlight_html(input: &str) -> String {
    panel::renderer::highlight_html(input)
}

/// Resolve a `Content-Type` header value (with or without parameters) to a
/// [`HttpResponseBodyKind`].
pub fn content_type_to_kind(content_type: Option<&str>) -> HttpResponseBodyKind {
    http::executor::content_type_to_kind(content_type)
}

/// File extension for a body kind (`.json`, `.xml`, `.html`, `.txt`).
pub fn extension_for_kind(kind: &HttpResponseBodyKind) -> &'static str {
    match kind {
        HttpResponseBodyKind::Json => ".json",
        HttpResponseBodyKind::Xml => ".xml",
        HttpResponseBodyKind::Html => ".html",
        HttpResponseBodyKind::Text | HttpResponseBodyKind::Binary => ".txt",
    }
}

/// Suggest a timestamped filename for a saved response body.
pub fn suggest_save_filename(kind: &HttpResponseBodyKind, when: i64) -> String {
    format!("response-{}{}", when, extension_for_kind(kind))
}
pub use request_parser::{CursorPosition, FileContext, HttpMethod, HttpRequest};
pub use response_formatter::{ExecutionStatus, HttpResponse, OutputType, TerminalOutput};

/// Render a response for the panel using default options for common use.
///
/// Thin wrapper over [`panel::renderer::render`] so consumers and tests can
/// render without importing the panel module directly.
pub fn render_response(response: &HttpResponse, options: &PanelRenderOptions) -> String {
    panel::renderer::render(response, options)
}

/// A reusable sample request used by tests.
#[doc(hidden)]
pub use request_parser::HttpRequestBuilder;

/// Construct a simple GET request fixture for tests.
#[doc(hidden)]
pub fn request_fixture() -> HttpRequest {
    use request_parser::HttpMethod;
    HttpRequestBuilder::new()
        .method(HttpMethod::GET)
        .url("https://example.com".to_string())
        .build()
}

/// Stable file key for the active buffer's response-variable store.
///
/// The 0.1.0 slash-command surface hands us buffer *content* but no path, so
/// per-file capture isolation falls back to a single active-buffer key
/// (documented deviation; one buffer is active at a time).
const ACTIVE_BUFFER_VAR_KEY: &str = "__active_buffer__";

/// Extension state and entry point
struct ZedRestClientExtension {
    /// Persistent last-execution state backing the dedicated response panel.
    /// A `Mutex` provides the required `Send`/`Sync` for the `Extension` trait
    /// while still allowing mutation from the `&self` `run_slash_command` hook.
    panel_session: std::sync::Mutex<ResponsePanelSession>,
    /// Loaded environment manager plus the per-launch active selection.
    ///
    /// The 0.1.0 host API has no durability surface, so the active environment
    /// is kept in memory for the lifetime of the extension (research.md #2).
    environment: std::sync::Mutex<variables::environment::EnvironmentManager>,
    /// Per-file response-variable captures served as the highest-precedence
    /// resolution scope (US4 / FR-007); cleared on file close or Clear.
    response_store: std::sync::Mutex<variables::response_store::ResponseVariableStore>,
    /// Shared Azure AD token cache (T029), keyed by `(tenant, client_id)`,
    /// retained for the extension session so tokens survive across requests.
    azure_token_cache: std::sync::Arc<std::sync::Mutex<auth::azure_ad::AzureTokenCache>>,
}

impl ZedRestClientExtension {
    fn new() -> Self {
        Self {
            panel_session: std::sync::Mutex::new(ResponsePanelSession::new()),
            environment: std::sync::Mutex::new(variables::environment::EnvironmentManager::new()),
            response_store: std::sync::Mutex::new(
                variables::response_store::ResponseVariableStore::new(),
            ),
            azure_token_cache: std::sync::Arc::new(std::sync::Mutex::new(
                auth::azure_ad::AzureTokenCache::new(),
            )),
        }
    }
}

impl zed::Extension for ZedRestClientExtension {
    fn new() -> Self {
        Self::new()
    }

    fn language_server_command(
        &mut self,
        _language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> zed::Result<zed::Command> {
        let path = worktree.which("kulala-ls").ok_or_else(|| {
            "kulala-ls not found. Install with: npm install -g @mistweaverco/kulala-ls".to_string()
        })?;

        Ok(zed::Command {
            command: path,
            args: vec!["--stdio".into()],
            env: vec![],
        })
    }

    fn run_slash_command(
        &self,
        command: zed::SlashCommand,
        args: Vec<String>,
        worktree: Option<&zed::Worktree>,
    ) -> zed::Result<zed::SlashCommandOutput> {
        match command.name.as_str() {
            "check-tools" => {
                let worktree = worktree.ok_or_else(|| "no worktree".to_string())?;

                let httpyac = worktree.which("httpyac");
                let kulala_ls = worktree.which("kulala-ls");
                let kulala_fmt = worktree.which("kulala-fmt");

                let check = |name: &str, found: &Option<String>| -> String {
                    match found {
                        Some(path) => format!("{}: found at {}", name, path),
                        None => format!("{}: NOT FOUND", name),
                    }
                };

                let _ = self.environment_runtime(Some(worktree));
                let config = self.engine_config(Some(worktree));
                let mode_label = match config.execution_mode {
                    ExecutionMode::Native => "zen-http native",
                    ExecutionMode::Cli => "httpYac CLI fallback",
                };

                let active_env_line = self
                    .environment
                    .lock()
                    .unwrap()
                    .active_name()
                    .map(|name| format!("Active Environment: {}", name))
                    .unwrap_or_else(|| {
                        "Active Environment: none (No Environment mode)".to_string()
                    });

                let lines: Vec<String> = [
                    active_env_line,
                    format!(
                        "Execution mode: {} ({})",
                        config.execution_mode.as_str(),
                        mode_label
                    ),
                    check("httpyac", &httpyac),
                    check("kulala-ls", &kulala_ls),
                    check("kulala-fmt", &kulala_fmt),
                ]
                .into_iter()
                .collect();

                Ok(zed::SlashCommandOutput {
                    text: lines.join("\n"),
                    sections: vec![],
                })
            }
            "set-environment" => {
                let env_name = args.first().cloned();
                let mut matrix = self.environment.lock().unwrap();
                let names = matrix.environment_names();
                match env_name.as_deref() {
                    Some(name) => match matrix.set_active(Some(name.to_string())) {
                        Ok(()) => Ok(zed::SlashCommandOutput {
                            text: format!("Current Environment: {}", name),
                            sections: vec![],
                        }),
                        Err(e) => Err(format!("{}", e)),
                    },
                    None => {
                        if names.is_empty() {
                            return Ok(zed::SlashCommandOutput {
                                text: "No environments found — create `environments.json` or `http-client.env.json` at the workspace root.".to_string(),
                                sections: vec![],
                            });
                        }
                        let mut lines = vec!["Set Environment: (active env listed)".to_string()];
                        for name in &names {
                            lines.push(format!(
                                "{}  {}",
                                if matrix.active_name() == Some(name.as_str()) {
                                    "*"
                                } else {
                                    " "
                                },
                                name
                            ));
                        }
                        Ok(zed::SlashCommandOutput {
                            text: lines.join("\n"),
                            sections: vec![],
                        })
                    }
                }
            }
            "send-request" => {
                let file_content = match Self::current_buffer(worktree, &args)? {
                    Some(content) => content,
                    None => return Ok(self.no_buffer_output()),
                };

                let requests = FileContext::parse_file(&file_content);
                if requests.is_empty() {
                    return Ok(self.no_buffer_output());
                }

                let config = self.engine_config(worktree);
                let body_limit = config.max_body_bytes;
                // Load the environment files once per launch so env variables
                // resolve even if the user never runs check-tools first.
                let _ = self.environment_runtime(worktree);
                let environment = self.environment.lock().unwrap();
                let mut store = self.response_store.lock().unwrap();
                for request in &requests {
                    // US4: (re)register this file's `@name = response.body.*`
                    // declarations (superseding any previous parse).
                    store.register_captures(ACTIVE_BUFFER_VAR_KEY, request.capture_defs().to_vec());
                }
                let mut out = String::new();
                let mut last_status = ExecutionStatus::Pending;

                for request in &requests {
                    let mut exec = RequestExecution::new(request.clone());
                    exec.azure_token_cache = Some(self.azure_token_cache.clone());
                    self.panel_session.lock().unwrap().begin(request.clone());
                    let scopes = ResolutionScopes {
                        response_store: Some(store.deref()),
                        file_key: Some(ACTIVE_BUFFER_VAR_KEY),
                        environment: Some(environment.deref()),
                    };
                    let result =
                        exec.execute(config.execution_mode.as_str(), body_limit, Some(&scopes));
                    match result {
                        Ok(()) => {
                            // US4: extract declared captures from the successful
                            // response so later requests in the file can use them.
                            let response = exec.response.as_ref().unwrap().clone();
                            if let Err(e) =
                                store.capture_from_response(ACTIVE_BUFFER_VAR_KEY, &response.body)
                            {
                                self.panel_session.lock().unwrap().fail(e.clone());
                                out.push_str(&format!("Error: {}\n", e));
                                last_status = ExecutionStatus::Failed;
                                continue;
                            }
                            self.panel_session
                                .lock()
                                .unwrap()
                                .complete(response.clone());
                            let panel =
                                panel::renderer::render(&response, &PanelRenderOptions::default());
                            out.push_str(&panel);
                            out.push('\n');
                            last_status = ExecutionStatus::Completed;
                        }
                        Err(e) => {
                            self.panel_session.lock().unwrap().fail(e.clone());
                            out.push_str(&format!("Error: {}\n", e));
                            // T022: surface the redacted resolution report so the
                            // user can see which variable failed and why.
                            if let Some(report) = &exec.resolution_report {
                                out.push_str(&report.render());
                            }
                            last_status = ExecutionStatus::Failed;
                        }
                    }
                }

                let summary_label = if out.is_empty() {
                    "0 responses".to_string()
                } else {
                    format!("{} responses", last_status)
                };

                let section = zed::SlashCommandOutputSection {
                    range: (0..out.len()).into(),
                    label: summary_label,
                };

                Ok(zed::SlashCommandOutput {
                    text: out,
                    sections: vec![section],
                })
            }
            "cancel-request" => {
                if self.panel_session.lock().unwrap().is_in_flight {
                    self.panel_session.lock().unwrap().cancel();
                }
                let text = "Cancelled current request.".to_string();
                Ok(zed::SlashCommandOutput {
                    text,
                    sections: vec![],
                })
            }
            "re-run" => {
                let last = self.panel_session.lock().unwrap().last_request().cloned();
                let last = match last {
                    Some(request) => request,
                    None => {
                        return Ok(self.no_buffer_output());
                    }
                };
                let mut exec = RequestExecution::new(last.clone());
                exec.azure_token_cache = Some(self.azure_token_cache.clone());
                self.panel_session.lock().unwrap().begin(last.clone());
                let config = self.engine_config(worktree);
                let body_limit = config.max_body_bytes;
                // US4: re-run uses the same per-file response-variable store so
                // captured values remain resolvable without re-parsing.
                let environment = self.environment.lock().unwrap();
                let mut store = self.response_store.lock().unwrap();
                store.register_captures(ACTIVE_BUFFER_VAR_KEY, last.capture_defs().to_vec());
                let scopes = ResolutionScopes {
                    response_store: Some(store.deref()),
                    file_key: Some(ACTIVE_BUFFER_VAR_KEY),
                    environment: Some(environment.deref()),
                };
                match exec.execute(config.execution_mode.as_str(), body_limit, Some(&scopes)) {
                    Ok(()) => {
                        let response = exec.response.as_ref().unwrap().clone();
                        self.panel_session
                            .lock()
                            .unwrap()
                            .complete(response.clone());
                        let panel =
                            panel::renderer::render(&response, &PanelRenderOptions::default());
                        Ok(zed::SlashCommandOutput {
                            text: panel,
                            sections: vec![],
                        })
                    }
                    Err(e) => {
                        self.panel_session.lock().unwrap().fail(e.clone());
                        let mut text = format!("Error: {}\n", e);
                        // T022: render the redacted resolution report on failure.
                        if let Some(report) = &exec.resolution_report {
                            text.push_str(&report.render());
                        }
                        Ok(zed::SlashCommandOutput {
                            text,
                            sections: vec![],
                        })
                    }
                }
            }
            "clear-variables" => {
                // US4 (T033): drop every captured response variable and capture
                // definition (Clear Variables / AS3).
                let mut store = self.response_store.lock().unwrap();
                store.clear_all();
                drop(store);
                Ok(zed::SlashCommandOutput {
                    text: "Cleared response variables.".to_string(),
                    sections: vec![],
                })
            }
            "save-response" => {
                let session = self.panel_session.lock().unwrap();
                let response = match &session.response {
                    Some(response) => response,
                    None => {
                        return Ok(zed::SlashCommandOutput {
                            text: "No response to save — send a request first.".to_string(),
                            sections: vec![],
                        });
                    }
                };
                let when = chrono::Utc::now().timestamp();
                let filename = suggest_save_filename(&response.body_kind, when);
                let mut text = format!(
                    "Save response body to `{}` ({} bytes):\n",
                    filename,
                    response.body.len()
                );
                if !response.body.is_empty() {
                    text.push('\n');
                    text.push_str(&response.body);
                }
                Ok(zed::SlashCommandOutput {
                    text,
                    sections: vec![],
                })
            }
            _ => Err(format!("unknown command: {}", command.name)),
        }
    }
}

impl ZedRestClientExtension {
    /// Read the active buffer text for a slash command.
    ///
    /// Slash-command args are not guaranteed to carry editor text in this API
    /// version, so we fall back to the `args` carrier when present.
    fn current_buffer(
        _worktree: Option<&zed::Worktree>,
        args: &[String],
    ) -> zed::Result<Option<String>> {
        if let Some(arg) = args.first() {
            return Ok(Some(arg.clone()));
        }
        Ok(None)
    }

    /// Load the runtime [`EngineConfig`] for the current context.
    ///
    /// Reads the `zed-rest-client.http.*` settings for the active worktree and
    /// falls back to defaults when the worktree is unavailable or the settings
    /// are missing/invalid.
    /// Re-read the environment / `.env` files at the worktree root through the
    /// host (`Worktree::read_text_file`) for the current dispatch.
    ///
    /// Loads fresh each call so edits to `environments.json` /
    /// `http-client.env.json` / `.env` apply without an extension reload
    /// (plan.md §Storage — no caching). The active-environment *selection*
    /// is preserved across reloads (per-launch, research.md #2).
    fn environment_runtime(&self, worktree: Option<&zed::Worktree>) -> zed::Result<()> {
        let mut matrix = self.environment.lock().unwrap();
        let active_previously = matrix.active_name().map(str::to_string);
        let worktree = worktree.ok_or_else(|| "no worktree".to_string())?;
        let root = worktree.root_path();
        let read = |_root: &str, filename: &str| -> Option<String> {
            worktree.read_text_file(filename).ok()
        };
        let mut loaded = variables::environment::load_environment_from_disk(&[&root], &read)
            .map_err(|e| format!("{}", e))?;
        if let Some(name) = active_previously {
            let _ = loaded.set_active(Some(name));
        }
        *matrix = loaded;
        Ok(())
    }

    /// Build the resolution scopes for the current file/execution.
    ///
    /// Carries the environment manager (never `None` once loaded) and — once
    /// response-store wiring lands (US4) — the per-file response variables.
    fn engine_config(&self, worktree: Option<&zed::Worktree>) -> EngineConfig {
        EngineConfig::from_settings(
            self.settings_u64(worktree, "timeoutMs"),
            self.settings_bool(worktree, "followRedirects"),
            self.settings_bool(worktree, "tlsVerify"),
            self.settings_usize(worktree, "maxBodyBytes"),
            self.settings_str(worktree, "executionMode").as_deref(),
        )
    }

    /// Read a `u64` setting for the active worktree, or `None`.
    fn settings_u64(&self, worktree: Option<&zed::Worktree>, key: &str) -> Option<u64> {
        serde_json::from_value(self.settings_value(worktree, key).into()).ok()
    }

    /// Read a `usize` setting for the active worktree, or `None`.
    fn settings_usize(&self, worktree: Option<&zed::Worktree>, key: &str) -> Option<usize> {
        serde_json::from_value(self.settings_value(worktree, key).into()).ok()
    }

    /// Read a `bool` setting for the active worktree, or `None`.
    fn settings_bool(&self, worktree: Option<&zed::Worktree>, key: &str) -> Option<bool> {
        match self.settings_value(worktree, key) {
            Some(serde_json::Value::Bool(b)) => Some(b),
            _ => None,
        }
    }

    /// Read a string setting for the active worktree, or `None`.
    fn settings_str(&self, worktree: Option<&zed::Worktree>, key: &str) -> Option<String> {
        match self.settings_value(worktree, key) {
            Some(serde_json::Value::String(s)) => Some(s),
            _ => None,
        }
    }

    /// Read a raw JSON setting value for a `zed-rest-client.http.*` key.
    fn settings_value(
        &self,
        worktree: Option<&zed::Worktree>,
        key: &str,
    ) -> Option<serde_json::Value> {
        use zed_extension_api::settings::LspSettings;

        let worktree = worktree?;
        let lsp_settings = match LspSettings::for_worktree("zed-rest-client", worktree) {
            Ok(settings) => settings,
            Err(_) => return None,
        };
        let settings_obj = lsp_settings.settings.as_ref()?;
        let http = settings_obj.get("http")?;
        http.get(key).cloned()
    }

    fn no_buffer_output(&self) -> zed::SlashCommandOutput {
        zed::SlashCommandOutput {
            text: format!(
                "Enter a request and re-run. {}",
                FileContext::no_requests_message()
            ),
            sections: vec![],
        }
    }
}

zed::register_extension!(ZedRestClientExtension);

#[cfg(test)]
mod tests {
    use super::*;
    use zed::Extension;

    fn command(name: &str) -> zed::SlashCommand {
        zed::SlashCommand {
            name: name.to_string(),
            description: String::new(),
            tooltip_text: String::new(),
            requires_argument: false,
        }
    }

    fn extension() -> super::ZedRestClientExtension {
        super::ZedRestClientExtension::new()
    }

    #[test]
    fn unknown_command_is_an_error() {
        let ext = extension();
        let result = ext.run_slash_command(command("nope"), vec![], None);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("unknown command"));
        assert!(err.contains("nope"));
    }

    #[test]
    fn clear_variables_reports_success() {
        let ext = extension();
        let output = ext
            .run_slash_command(command("clear-variables"), vec![], None)
            .unwrap();
        assert_eq!(output.text, "Cleared response variables.");
    }

    #[test]
    fn cancel_request_with_nothing_in_flight() {
        let ext = extension();
        let output = ext
            .run_slash_command(command("cancel-request"), vec![], None)
            .unwrap();
        assert_eq!(output.text, "Cancelled current request.");
    }

    #[test]
    fn cancel_request_marks_in_flight_cancelled() {
        let ext = extension();
        ext.panel_session.lock().unwrap().begin(request_fixture());
        let output = ext
            .run_slash_command(command("cancel-request"), vec![], None)
            .unwrap();
        assert_eq!(output.text, "Cancelled current request.");
        let session = ext.panel_session.lock().unwrap();
        assert!(session.last_cancelled);
        assert_eq!(session.status, ExecutionStatus::Cancelled);
    }

    #[test]
    fn save_response_without_a_response() {
        let ext = extension();
        let output = ext
            .run_slash_command(command("save-response"), vec![], None)
            .unwrap();
        assert_eq!(output.text, "No response to save — send a request first.");
    }

    #[test]
    fn save_response_emits_body_and_filename() {
        let ext = extension();
        let response = crate::response_formatter::HttpResponse::builder()
            .status_text("OK".to_string())
            .body("{\"ok\":true}".to_string())
            .body_kind(crate::HttpResponseBodyKind::Json)
            .build();
        ext.panel_session.lock().unwrap().complete(response);
        let output = ext
            .run_slash_command(command("save-response"), vec![], None)
            .unwrap();
        assert!(output.text.contains("Save response body to"));
        assert!(output.text.contains(".json"));
        assert!(output.text.contains("{\"ok\":true}"));
    }

    #[test]
    fn send_request_without_content_returns_prompt() {
        let ext = extension();
        let output = ext
            .run_slash_command(command("send-request"), vec![], None)
            .unwrap();
        assert!(output.text.contains("Enter a request and re-run."));
    }

    #[test]
    fn send_request_with_empty_file_returns_prompt() {
        let ext = extension();
        let output = ext
            .run_slash_command(command("send-request"), vec!["".to_string()], None)
            .unwrap();
        assert!(output.text.contains("Enter a request and re-run."));
    }

    #[test]
    fn send_request_undefined_variable_fails_before_io() {
        let ext = extension();
        let file = "GET https://example.com/{{API_KEY}}\n\n".to_string();
        let output = ext
            .run_slash_command(command("send-request"), vec![file], None)
            .unwrap();
        assert!(output.text.contains("Error:"));
        assert!(output.text.contains("API_KEY"));
        assert!(output.sections.len() == 1);
    }

    #[test]
    fn set_environment_with_no_environments_lists_hint() {
        let ext = extension();
        let output = ext
            .run_slash_command(command("set-environment"), vec![], None)
            .unwrap();
        assert!(output.text.contains("No environments found"));
    }

    #[test]
    fn set_environment_unknown_name_errors() {
        let ext = extension();
        let result =
            ext.run_slash_command(command("set-environment"), vec!["prod".to_string()], None);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("prod"));
    }

    #[test]
    fn set_environment_lists_and_activates() {
        let ext = extension();
        {
            let mut matrix = ext.environment.lock().unwrap();
            let mut loaded = variables::environment::EnvironmentManager::load(
                Some(r#"{"prod":{"API_KEY":"xyz"}}"#),
                variables::environment::FileSource::EnvironmentsJson,
            )
            .unwrap();
            loaded.set_active(Some("prod".to_string())).unwrap();
            *matrix = loaded;
        }
        let listed = ext
            .run_slash_command(command("set-environment"), vec![], None)
            .unwrap();
        assert!(listed.text.contains("prod"));
        assert!(listed.text.contains("*"));

        let activated = ext
            .run_slash_command(command("set-environment"), vec!["prod".to_string()], None)
            .unwrap();
        assert_eq!(activated.text, "Current Environment: prod");
    }

    #[test]
    fn re_run_without_last_request_returns_prompt() {
        let ext = extension();
        let output = ext
            .run_slash_command(command("re-run"), vec![], None)
            .unwrap();
        assert!(output.text.contains("Enter a request and re-run."));
    }

    #[test]
    fn re_run_failing_request_reports_error() {
        let ext = extension();
        let request = request_parser::HttpRequestBuilder::new()
            .method(request_parser::HttpMethod::GET)
            .url("https://example.com/{{TOKEN}}".to_string())
            .name(Some("with token".to_string()))
            .build();
        ext.panel_session.lock().unwrap().begin(request);
        let output = ext
            .run_slash_command(command("re-run"), vec![], None)
            .unwrap();
        assert!(output.text.contains("Error:"));
        assert!(output.text.contains("TOKEN"));
    }
}
