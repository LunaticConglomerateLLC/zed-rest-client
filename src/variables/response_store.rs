//! Per-file response-variable store (US4 / FR-007).
//!
//! Captures `@name = response.body.path` values from the most recent JSON
//! response for a file and serves them to the resolver as the highest
//! precedence scope. Cleared on file close or the `Clear Variables` command;
//! never persisted to disk (contracts/environment-store.md).

use crate::error_handler::ExecutionError;
use std::collections::HashMap;

/// A declared `@name = response.body.path` capture definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureDef {
    /// Variable name to bind (left of `=`).
    pub name: String,
    /// JSON path segments after `response.body.` (dotted fields and `[n]`).
    pub path: String,
}

/// Extracts a JSON path (`field`, `arr[0].field`, ...) from a body string.
///
/// The path is walked against the `serde_json::Value` tree per `research.md`
/// #6; a missing segment or non-JSON body yields [`ExecutionError::ExtractionFailure`]
/// naming the path (FR-012).
pub fn extract_by_path(body: &str, path: &str) -> Result<String, ExecutionError> {
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|_| ExecutionError::ExtractionFailure(path.to_string()))?;
    extract_from_value(&value, path)
        .ok_or_else(|| ExecutionError::ExtractionFailure(path.to_string()))
}

/// Tree-walk `value` following dotted fields and `[n]` index segments.
pub fn extract_from_value(value: &serde_json::Value, path: &str) -> Option<String> {
    let mut current = value;
    let mut segment_start = 0usize;
    let chars: Vec<char> = path.chars().collect();
    let mut i = 0usize;

    while i < chars.len() {
        match chars[i] {
            '.' => {
                if segment_start == i {
                    i += 1;
                    segment_start = i;
                    continue;
                }
                let field: String = chars[segment_start..i].iter().collect();
                current = current.get(&field)?;
                segment_start = i + 1;
                i += 1;
            }
            '[' => {
                let field: String = chars[segment_start..i].iter().collect();
                if !field.is_empty() {
                    current = current.get(&field)?;
                }
                // Skip keys like `["x"]` enclosed in quotes, consuming the
                // closing quote and the bracket so they never become a field.
                if i + 1 < chars.len() && (chars[i + 1] == '"' || chars[i + 1] == '\'') {
                    let idx = chars[i + 2..].iter().position(|&c| c == chars[i + 1])?;
                    let key: String = chars[i + 2..i + 2 + idx].iter().collect();
                    current = current.get(&key)?;
                    i = i + 2 + idx; // skip to closing quote
                    if i + 1 < chars.len() && chars[i + 1] == ']' {
                        i += 1; // consume the closing bracket
                    }
                } else {
                    let close = chars[i + 1..].iter().position(|&c| c == ']')?;
                    let raw: String = chars[i + 1..i + 1 + close].iter().collect();
                    let idx: usize = raw.trim().parse().ok()?;
                    let arr = current.as_array()?;
                    current = arr.get(idx)?;
                    i = i + 1 + close;
                }
                segment_start = i + 1;
                i += 1;
            }
            _ => i += 1,
        }
    }

    // Trailing field after the final dot, if any.
    if segment_start < chars.len() {
        let field: String = chars[segment_start..].iter().collect();
        current = current.get(&field)?;
    }

    match current {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Null => None,
        _ => Some(current.to_string()),
    }
}

/// Per-file capture storage.
#[derive(Debug, Clone, Default)]
pub struct ResponseVariableStore {
    /// file key → captured name → value.
    stores: HashMap<String, HashMap<String, String>>,
    /// file key → declared capture definitions, in source order.
    captures: HashMap<String, Vec<CaptureDef>>,
}

impl ResponseVariableStore {
    /// Create an empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register the ordered capture definitions declared for a file.
    ///
    /// Re-registration replaces prior definitions for that file (the file was
    /// re-parsed/superseded). Duplicate names within a file: last wins.
    pub fn register_captures(&mut self, file_key: &str, defs: Vec<CaptureDef>) {
        self.captures.insert(file_key.to_string(), defs);
    }

    /// Capture every registered definition for `file_key` from `body`.
    ///
    /// Extracts each path; a missing/non-JSON path yields `ExtractionFailure`.
    /// Prior captures for the file are retained on partial failure.
    pub fn capture_from_response(
        &mut self,
        file_key: &str,
        body: &str,
    ) -> Result<(), ExecutionError> {
        let defs = self.captures.get(file_key).cloned().unwrap_or_default();
        for def in &defs {
            let value = extract_by_path(body, &def.path)?;
            self.stores
                .entry(file_key.to_string())
                .or_default()
                .insert(def.name.clone(), value);
        }
        Ok(())
    }

    /// Lookup a captured value for a file (highest-precedence scope).
    pub fn get(&self, file_key: &str, name: &str) -> Option<&str> {
        self.stores
            .get(file_key)
            .and_then(|map| map.get(name))
            .map(String::as_str)
    }

    /// Drop all captures and definitions for a file (file close / Clear).
    pub fn clear_file(&mut self, file_key: &str) {
        self.stores.remove(file_key);
        self.captures.remove(file_key);
    }

    /// Registered capture definitions for a file.
    pub fn captures_for(&self, file_key: &str) -> &[CaptureDef] {
        self.captures
            .get(file_key)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Clear every file's captures (global Clear Variables).
    pub fn clear_all(&mut self) {
        self.stores.clear();
        self.captures.clear();
    }
}
