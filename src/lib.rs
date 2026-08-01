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
//! - [`executor`]: Delegates request execution to external HTTP tools
//! - [`response_formatter`]: Formats HTTP responses for terminal display
//! - [`error_handler`]: Provides error types and error message formatting
//!
//! # Usage
//!
//! Users can execute HTTP requests by:
//! 1. Opening or creating a `.http` or `.rest` file
//! 2. Writing HTTP requests using standard HTTP request format
//! 3. Placing the cursor on a request line
//! 4. Invoking the "Send Request" command
//! 5. Viewing the response in the terminal panel

#![deny(clippy::all)]

mod error_handler;
mod executor;
mod request_parser;
mod response_formatter;

use zed_extension_api as zed;

// Re-export main types for external use if needed
pub use error_handler::{ExecutionError, RequestParseError};
pub use executor::RequestExecution;
pub use request_parser::{CursorPosition, FileContext, HttpMethod, HttpRequest};
pub use response_formatter::{ExecutionStatus, HttpResponse, OutputType, TerminalOutput};

/// Extension state and entry point
struct ZedRestClientExtension;

impl zed::Extension for ZedRestClientExtension {
    fn new() -> Self {
        Self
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
        _args: Vec<String>,
        _worktree: Option<&zed::Worktree>,
    ) -> zed::Result<zed::SlashCommandOutput> {
        match command.name.as_str() {
            "check-tools" => {
                let worktree = _worktree.ok_or_else(|| "no worktree".to_string())?;

                let httpyac = worktree.which("httpyac");
                let kulala_ls = worktree.which("kulala-ls");
                let kulala_fmt = worktree.which("kulala-fmt");

                let check = |name: &str, found: &Option<String>| -> String {
                    match found {
                        Some(path) => format!("{}: found at {}", name, path),
                        None => format!("{}: NOT FOUND", name),
                    }
                };

                let lines = [
                    check("httpyac", &httpyac),
                    check("kulala-ls", &kulala_ls),
                    check("kulala-fmt", &kulala_fmt),
                ];

                Ok(zed::SlashCommandOutput {
                    text: lines.join("\n"),
                    sections: vec![],
                })
            }
            "send-request" => Ok(zed::SlashCommandOutput {
                text: FileContext::no_requests_message().to_string(),
                sections: vec![],
            }),
            _ => Err(format!("unknown command: {}", command.name)),
        }
    }
}

zed::register_extension!(ZedRestClientExtension);
