//! Placeholder resolution engine.
//!
//! Resolves `{{...}}` placeholders in a string against a fixed precedence
//! chain (FR-011): request-scoped response variables → dynamic generators →
//! active environment → `.env` → process environment. Produces a per-execution
//! [`ResolutionReport`] with redacted values (FR-010/FR-009).

use crate::variables::dynamic::resolve_dynamic;
use crate::variables::environment::EnvironmentManager;
use crate::variables::response_store::ResponseVariableStore;
use std::collections::HashMap;
use std::collections::HashSet;

/// Maximum recursion depth for nested placeholders.
pub const DEPTH_CAP: u32 = 10;

/// Kind of variable source, recorded in the resolution report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VariableKind {
    /// A request-scoped response variable (`@name = response.body.path`).
    Response,
    /// A system dynamic generator (`$guid`, `$timestamp`, ...).
    Dynamic,
    /// A value from the active named environment.
    Environment,
    /// A value from the workspace `.env` file.
    Dotenv,
    /// A value from the process environment.
    ProcessEnv,
}

impl VariableKind {
    fn label(&self) -> &'static str {
        match self {
            VariableKind::Response => "response",
            VariableKind::Dynamic => "dynamic",
            VariableKind::Environment => "environment",
            VariableKind::Dotenv => "dotenv",
            VariableKind::ProcessEnv => "process",
        }
    }
}

/// The outcome of a single variable lookup in [`ResolutionReport`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolutionEntry {
    /// Referenced variable name (without `{{ }}`).
    pub name: String,
    /// Source kind, when resolved.
    pub kind: VariableKind,
    /// Whether the lookup succeeded.
    pub resolved: bool,
    /// Redacted value: `"***"` for environment-like sources; only dynamic
    /// values may display literally (non-sensitive).
    pub display_value: String,
    /// Failure reason when `resolved == false`.
    pub reason: Option<String>,
    /// Source location when available.
    pub line: Option<usize>,
    pub col: Option<usize>,
}

/// Per-execution outcome of variable lookup (FR-010).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResolutionReport {
    /// One entry per referenced variable.
    pub entries: Vec<ResolutionEntry>,
    /// True when any entry failed to resolve.
    pub failed: bool,
}

impl ResolutionEntry {
    /// Build a synthetic failure entry (used for auth-directive errors).
    pub fn new_failed(name: String, kind: VariableKind, reason: Option<String>) -> Self {
        Self {
            name,
            kind,
            resolved: false,
            display_value: String::new(),
            reason,
            line: None,
            col: None,
        }
    }
}

impl ResolutionReport {
    /// Create an empty report.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether any referenced variable failed to resolve.
    pub fn is_failed(&self) -> bool {
        self.failed
    }

    /// First unresolved entry, if any, for surfacing a blocking error.
    pub fn first_failure(&self) -> Option<&ResolutionEntry> {
        self.entries.iter().find(|e| !e.resolved)
    }

    /// Failed entries as diagnostics-ready issues (T020).
    ///
    /// Kept diagnostic-ready for a future host API; not published today
    /// (documented deviation in plan.md Complexity Tracking #1).
    pub fn issues(&self) -> Vec<VariableIssue> {
        self.entries
            .iter()
            .filter(|e| !e.resolved)
            .map(|e| VariableIssue {
                line: e.line,
                col: e.col,
                message: e.reason.clone().unwrap_or_else(|| {
                    format!("Variable \"{{{{{}::}}}}\" failed to resolve", e.name)
                }),
            })
            .collect()
    }

    /// Render a human-readable, redacted report for the panel (FR-010).
    pub fn render(&self) -> String {
        if self.entries.is_empty() {
            return String::new();
        }
        let mut out = String::from("Variables:\n");
        for entry in &self.entries {
            if entry.resolved {
                out.push_str(&format!(
                    "  {} => {} ({})\n",
                    entry.name,
                    entry.display_value,
                    entry.kind.label()
                ));
            } else {
                let reason = entry.reason.as_deref().unwrap_or("undefined");
                out.push_str(&format!(
                    "  {} => {} ({})\n",
                    entry.name,
                    reason,
                    entry.kind.label()
                ));
            }
        }
        out
    }
}

/// A placeholder issue surfaced for future diagnostics (not published — the
/// 0.1.0 host API has no diagnostic surface; kept diagnostic-ready).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableIssue {
    /// Line (0-based) where the placeholder appears, when known.
    pub line: Option<usize>,
    /// Column (0-based) where the placeholder appears, when known.
    pub col: Option<usize>,
    /// Human-readable issue description.
    pub message: String,
}

/// The scope stack a single resolution is resolved against.
///
/// Carries the per-file response store and the environment manager; dynamic
/// and process scopes are applied by the resolver itself.
#[derive(Debug, Default, Clone)]
pub struct ResolutionScopes<'a> {
    /// Per-file response-variable store (highest precedence).
    pub response_store: Option<&'a ResponseVariableStore>,
    /// The current file key into the response store.
    pub file_key: Option<&'a str>,
    /// Environment manager (active env + `.env`).
    pub environment: Option<&'a EnvironmentManager>,
}

/// The result of resolving a string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolutionResult {
    /// Fully resolved text (placeholders substituted).
    pub text: String,
    /// Per-variable outcome report.
    pub report: ResolutionReport,
}

impl ResolutionResult {
    /// Whether resolution failed on any variable.
    pub fn failed(&self) -> bool {
        self.report.failed
    }
}

/// Redacted placeholder shown for environment-like sources.
pub const REDACTED: &str = "***";

/// Resolve all placeholders in `input` against `scopes`.
///
/// Nested placeholder values resolve recursively (depth-capped, cycle-detected);
/// the first hit per the FR-011 precedence chain wins, and each lookup is
/// recorded — redacted — in the report. See `contracts/variables-engine.md`.
pub fn resolve(input: &str, scopes: &ResolutionScopes) -> ResolutionResult {
    let mut resolver = Resolver {
        scopes,
        report: ResolutionReport::new(),
        in_progress: HashSet::new(),
        depth_stack: 0,
    };
    let text = resolver.resolve_text(input);
    ResolutionResult {
        text,
        report: resolver.report,
    }
}

/// Internal cursor for a single resolution pass.
struct Resolver<'a> {
    scopes: &'a ResolutionScopes<'a>,
    report: ResolutionReport,
    in_progress: HashSet<String>,
    depth_stack: u32,
}

impl<'a> Resolver<'a> {
    /// Substitute every `{{ ... }}` span in `text`.
    fn resolve_text(&mut self, text: &str) -> String {
        let spans = scan_spans(text);
        if spans.is_empty() {
            return text.to_string();
        }
        if self.depth_stack >= DEPTH_CAP {
            let err = format!("Variable resolution exceeded depth {}.", DEPTH_CAP);
            self.record(
                "<nested>".to_string(),
                VariableKind::Environment,
                String::new(),
                false,
                Some(err),
            );
            return text.to_string();
        }

        let mut out = String::with_capacity(text.len());
        let mut cursor = 0usize;
        for span in spans {
            out.push_str(&text[cursor..span.start]);
            if span.inner.starts_with('$') {
                out.push_str(&self.resolve_dynamic(&span.inner));
            } else {
                out.push_str(&self.resolve_lookup(&span.inner));
            }
            cursor = span.end;
        }
        out.push_str(&text[cursor..]);
        out
    }

    /// Dispatch a `$generator [args]` invocation.
    fn resolve_dynamic(&mut self, inner: &str) -> String {
        let key = inner.trim_start_matches('$');
        let resolved_dotenv: HashMap<String, String> = self
            .scopes
            .environment
            .map(|env| env.dotenv_values().clone())
            .unwrap_or_default();
        match resolve_dynamic(inner, &resolved_dotenv) {
            Ok(value) => {
                self.record(
                    key.to_string(),
                    VariableKind::Dynamic,
                    value.clone(),
                    true,
                    None,
                );
                value
            }
            Err(e) => {
                let reason = e.to_string();
                self.record(
                    key.to_string(),
                    VariableKind::Dynamic,
                    String::new(),
                    false,
                    Some(reason),
                );
                // Leave the placeholder as written so the executor can block on it.
                format!("{{{{{}}}}}", inner)
            }
        }
    }

    /// Look up `name` through the precedence chain, recursing into its value.
    fn resolve_lookup(&mut self, name: &str) -> String {
        if self.in_progress.contains(name) {
            let reason = format!(
                "Circular variable reference involving \"{{{{{}}}}}\".",
                name
            );
            self.record(
                name.to_string(),
                VariableKind::Environment,
                String::new(),
                false,
                Some(reason),
            );
            return format!("{{{{{}}}}}", name);
        }

        let (kind, value) = self.lookup_chain(name);
        match value {
            Some(value) => {
                self.in_progress.insert(name.to_string());
                self.depth_stack += 1;
                let resolved = self.resolve_text(&value);
                self.depth_stack -= 1;
                self.in_progress.remove(name);

                let display = if is_environment_kind(&kind) {
                    REDACTED.to_string()
                } else {
                    resolved.clone()
                };
                self.record(name.to_string(), kind, display, true, None);
                resolved
            }
            None => {
                let reason = format!(
                    "Variable \"{{{{{}}}}}\" is not defined in current environment.",
                    name
                );
                self.record(
                    name.to_string(),
                    VariableKind::Environment,
                    String::new(),
                    false,
                    Some(reason),
                );
                // Leave the placeholder so the executor can surface the exact name.
                format!("{{{{{}}}}}", name)
            }
        }
    }

    /// Walk the FR-011 precedence chain, returning the first hit.
    fn lookup_chain(&self, name: &str) -> (VariableKind, Option<String>) {
        // 1. Request-scoped response variables.
        if let (Some(store), Some(key)) = (self.scopes.response_store, self.scopes.file_key) {
            if let Some(value) = store.get(key, name) {
                return (VariableKind::Response, Some(value.to_string()));
            }
        }
        // 3a. Active environment.
        if let Some(env) = self.scopes.environment {
            if let Some(value) = env.lookup(name) {
                return (VariableKind::Environment, Some(value.to_string()));
            }
        }
        // 3b. Workspace `.env`.
        if let Some(env) = self.scopes.environment {
            if let Some(value) = env.lookup_dotenv(name) {
                return (VariableKind::Dotenv, Some(value.to_string()));
            }
        }
        // 4. Process environment (final fallback).
        if let Ok(value) = std::env::var(name) {
            return (VariableKind::ProcessEnv, Some(value));
        }
        (VariableKind::Environment, None)
    }

    fn record(
        &mut self,
        name: String,
        kind: VariableKind,
        display: String,
        resolved: bool,
        reason: Option<String>,
    ) {
        self.report.entries.push(ResolutionEntry {
            name,
            kind,
            resolved,
            display_value: display,
            reason,
            line: None,
            col: None,
        });
        if !resolved {
            self.report.failed = true;
        }
    }
}

fn is_environment_kind(kind: &VariableKind) -> bool {
    matches!(
        kind,
        VariableKind::Environment | VariableKind::Dotenv | VariableKind::ProcessEnv
    )
}

/// A `{{ ... }}` span found in the input.
struct Span {
    /// Inner content between `{{` and `}}` (a name or `$gen args`).
    inner: String,
    /// Byte offset of the opening `{{`.
    start: usize,
    /// Byte offset just past the closing `}}`.
    end: usize,
}

/// Scan for `{{ ... }}` spans. No brace escaping in this release.
fn scan_spans(input: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        if bytes[i] == b'{' && bytes[i + 1] == b'{' {
            match find_close(input, i + 2) {
                Some(close) => {
                    spans.push(Span {
                        inner: input[i + 2..close].to_string(),
                        start: i,
                        end: close + 2,
                    });
                    i = close + 2;
                    continue;
                }
                None => i += 2,
            }
        } else {
            i += 1;
        }
    }
    spans
}

/// Find the byte index of the closing `}}` starting from `start`.
fn find_close(input: &str, start: usize) -> Option<usize> {
    let bytes = input.as_bytes();
    let mut i = start;
    while i + 1 < bytes.len() {
        if bytes[i] == b'}' && bytes[i + 1] == b'}' {
            return Some(i);
        }
        i += 1;
    }
    None
}
