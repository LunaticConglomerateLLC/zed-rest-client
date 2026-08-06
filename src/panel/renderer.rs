//! Response panel renderer.
//!
//! Produces the terminal-panel text for a [`HttpResponse`] per
//! `contracts/response-panel.md`: a color-coded status line, header rows, and a
//! syntax-highlighted body (this phase: JSON/XML/HTML/Text via ANSI).

use std::collections::HashMap;

use crate::auth::redactor::CredentialRedactor;
use crate::panel::assets::{painted, BLUE, CYAN, DIM, GREEN, MAGENTA, RED, YELLOW};
use crate::HttpResponse;

/// Redaction applied to header values before any panel rendering (SC-006 /
/// FR-012): a server echoing `Authorization`, `X-Amz-*`, or any secret-bearing
/// header never prints raw credentials in the panel.
fn redact_header_value(name: &str, value: &str) -> String {
    CredentialRedactor.redact_header(name, value)
}

/// Classification of a response body for rendering and saving.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpResponseBodyKind {
    /// JSON (or `+json` structured type).
    Json,
    /// XML (or `+xml` structured type).
    Xml,
    /// HTML.
    Html,
    /// Plain text (default / unknown / empty).
    Text,
    /// Binary body (placeholder messaging this phase).
    Binary,
}

/// Options controlling panel rendering.
#[derive(Debug, Clone)]
pub struct PanelRenderOptions {
    /// Whether to show header rows (default `true`).
    pub show_headers: bool,
    /// Whether to show the execution timing on the status line (default `true`).
    pub show_timing: bool,
    /// Whether to apply syntax highlighting (default `true`).
    pub syntax_highlight: bool,
    /// Cap for body bytes rendered before truncation messaging.
    pub max_body_bytes: usize,
}

impl Default for PanelRenderOptions {
    fn default() -> Self {
        Self {
            show_headers: true,
            show_timing: true,
            syntax_highlight: true,
            max_body_bytes: 10_485_760,
        }
    }
}

/// Color for `status_code`.
fn status_color(code: u16) -> &'static str {
    match code {
        200..=299 => GREEN,
        300..=399 => YELLOW,
        400..=599 => RED,
        _ => CYAN,
    }
}

/// Format the status line: `HTTP {code} {text} · {ms}ms`.
pub fn format_status_line(response: &HttpResponse, show_timing: bool) -> String {
    let status = format!("HTTP {} {}", response.status_code, response.status_text);
    let painted = painted(status_color(response.status_code), &status);
    if show_timing {
        format!("{} · {}ms", painted, response.execution_time_ms)
    } else {
        painted
    }
}

/// Render header rows as `name: value`, redacting sensitive values (SC-006).
fn render_headers(headers: &HashMap<String, String>) -> String {
    let mut rows: Vec<(&String, &String)> = headers.iter().collect();
    rows.sort_by(|a, b| a.0.cmp(b.0));
    rows.iter()
        .map(|(k, v)| format!("{}: {}", painted(CYAN, k), redact_header_value(k, v)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Render a single header line (thin wrapper for reuse; public for tests),
/// redacting sensitive values (SC-006).
#[allow(dead_code)]
pub fn format_header_row(name: &str, value: &str) -> String {
    format!(
        "{}: {}",
        painted(CYAN, name),
        redact_header_value(name, value)
    )
}

/// Escape the raw body into a safe plain-text representation, capped to a
/// prefix so panel output never bloats.
pub fn render_body_as_plain(body: &str, max_bytes: usize) -> (String, bool) {
    if body.len() <= max_bytes {
        (body.to_string(), false)
    } else {
        (body.chars().take(max_bytes).collect(), true)
    }
}

/// Render the body by its kind, honoring `PanelRenderOptions`.
pub fn render_body(
    body: &str,
    kind: &HttpResponseBodyKind,
    show_headers_dummy: bool,
    max_bytes: usize,
) -> (String, bool) {
    let _ = show_headers_dummy;
    let (limited, truncated) = render_body_as_plain(body, max_bytes);
    let rendered = match kind {
        HttpResponseBodyKind::Json => {
            if limited.trim_start().is_empty() {
                limited
            } else if limited.trim_start().starts_with('{') || limited.trim_start().starts_with('[')
            {
                highlight_json(&limited)
            } else {
                highlight_json_scalar(&limited)
            }
        }
        HttpResponseBodyKind::Xml => highlight_xml(&limited),
        HttpResponseBodyKind::Html => highlight_html(&limited),
        HttpResponseBodyKind::Binary => format!(
            "Binary content ({} bytes) — use Save Response to inspect",
            body.len()
        ),
        HttpResponseBodyKind::Text => limited,
    };
    (rendered, truncated)
}

/// Full panel render — the contract entry point.
pub fn render(response: &HttpResponse, options: &PanelRenderOptions) -> String {
    let status = format_status_line(response, options.show_timing);
    let mut out = status;

    if options.show_headers && !response.headers.is_empty() {
        out.push('\n');
        out.push('\n');
        out.push_str(&render_headers(&response.headers));
    }

    if !response.body.is_empty() {
        out.push('\n');
        out.push('\n');
    }

    let (body, truncated) = render_body(
        &response.body,
        &response.body_kind,
        options.show_headers,
        options.max_body_bytes,
    );
    out.push_str(&body);

    if truncated {
        out.push_str("\n\n");
        out.push_str(&painted(
            DIM,
            &format!(
                "\u{23f8} body truncated at {} bytes (see Save Response)",
                options.max_body_bytes
            ),
        ));
    }

    out
}

/// Minimal JSON syntax highlighter (blue for punctuation/keys-lite approach).
pub fn highlight_json(input: &str) -> String {
    // Structural tokens stay blue; string values get magenta, keys dim/cyan.
    let mut out = String::with_capacity(input.len() + 32);
    let bytes: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < bytes.len() {
        let ch = bytes[i];
        match ch {
            '"' => {
                // scan string literal
                let start = i;
                i += 1;
                let mut in_string = Vec::new();
                in_string.push('"');
                while i < bytes.len() {
                    let c = bytes[i];
                    in_string.push(c);
                    if c == '\\' && i + 1 < bytes.len() {
                        in_string.push(bytes[i + 1]);
                        i += 2;
                        continue;
                    }
                    if c == '"' {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                let content: String = in_string.iter().collect();
                // Keys end with a following ':' (non-colon after whitespace) => cyan; else value => magenta
                let mut scan = i;
                let mut is_key = false;
                while scan < bytes.len()
                    && (bytes[scan] == ' '
                        || bytes[scan] == '\t'
                        || bytes[scan] == '\n'
                        || bytes[scan] == '\r')
                {
                    scan += 1;
                }
                if scan < bytes.len() && bytes[scan] == ':' {
                    is_key = true;
                }
                if is_key {
                    out.push_str(&painted(CYAN, &content));
                } else {
                    out.push_str(&painted(MAGENTA, &content));
                }
                let _ = start;
            }
            '{' | '}' | '[' | ']' | ',' | ':' => {
                out.push_str(&painted(BLUE, &ch.to_string()));
                i += 1;
            }
            _ => {
                out.push(ch);
                i += 1;
            }
        }
    }
    out
}

/// Highlight a JSON scalar (e.g. `true`, `42`, `null`).
fn highlight_json_scalar(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.len() != input.len() {
        // preserve leading whitespace
        format!(
            "{}{}",
            &input[..(input.len() - input.trim_start().len())],
            painted(BLUE, trimmed)
        )
    } else {
        painted(BLUE, trimmed)
    }
}

/// Minimal XML/HTML-tag highlighter (tags blue, attribute values magenta).
fn highlight_tagged(input: &str, _is_html_aware: bool) -> String {
    let mut out = String::new();
    let mut i = 0;
    let chars: Vec<char> = input.chars().collect();
    while i < chars.len() {
        let c = chars[i];
        match c {
            '<' => {
                out.push_str(&painted(BLUE, "<"));
                i += 1;
                // advance to cover element name
                while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '>' {
                    out.push(chars[i]);
                    i += 1;
                }
                // swallow following whitespace, then optional attrs
                out.push(' ');
                i += 1;
                while i < chars.len() && chars[i] != '>' {
                    // attr value in quotes => magenta
                    if chars[i] == '"' || chars[i] == '\'' {
                        let quote = chars[i];
                        out.push_str(&painted(MAGENTA, &quote.to_string()));
                        i += 1;
                        while i < chars.len() && chars[i] != quote {
                            out.push(chars[i]);
                            i += 1;
                        }
                        if i < chars.len() {
                            out.push_str(&painted(MAGENTA, &chars[i].to_string()));
                            i += 1;
                        }
                    } else {
                        out.push(chars[i]);
                        i += 1;
                    }
                }
                if i < chars.len() {
                    out.push_str(&painted(BLUE, ">"));
                    i += 1;
                }
            }
            '>' => {
                out.push_str(&painted(BLUE, ">"));
                i += 1;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// Highlight XML content.
pub fn highlight_xml(input: &str) -> String {
    highlight_tagged(input, false)
}

/// Highlight HTML content.
pub fn highlight_html(input: &str) -> String {
    highlight_tagged(input, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_response(status: u16, body: &str) -> HttpResponse {
        HttpResponse::builder()
            .status_code(status)
            .status_text(if status == 200 {
                "OK".into()
            } else {
                "Found".into()
            })
            .body(body.to_string())
            .execution_time_ms(123)
            .request_id("id".to_string())
            .build()
    }

    #[test]
    fn status_color_is_applied() {
        let r = sample_response(200, "");
        assert!(format_status_line(&r, true).contains("\x1b[1;32m"));
        let r3 = sample_response(302, "");
        assert!(format_status_line(&r3, false).contains("\x1b[1;33m"));
        let r5 = sample_response(500, "");
        assert!(format_status_line(&r5, false).contains("\x1b[1;31m"));
    }

    #[test]
    fn status_line_has_timing() {
        let r = sample_response(200, "");
        assert!(format_status_line(&r, true).contains("123ms"));
    }

    #[test]
    fn render_redacts_sensitive_header_values() {
        let mut h = HashMap::new();
        h.insert("content-type".to_string(), "application/json".to_string());
        h.insert(
            "Authorization".to_string(),
            "Basic username:password".to_string(),
        );
        h.insert(
            "X-Amz-Security-Token".to_string(),
            "some-session-token".to_string(),
        );
        let rendered = render_headers(&h);
        assert!(rendered.contains(": application/json"));
        assert!(
            !rendered.contains("username:password"),
            "raw credential leaked: {rendered}"
        );
        assert!(
            !rendered.contains("some-session-token"),
            "session token leaked: {rendered}"
        );
        assert!(
            rendered.contains(": ***"),
            "redacted row for sensitive header missing: {rendered}"
        );
        assert!(
            !rendered.contains("username:password"),
            "credential value leaked: {rendered}"
        );
        assert!(
            !rendered.contains("some-session-token"),
            "session token leaked: {rendered}"
        );
    }

    #[test]
    fn format_header_row_redacts_sensitive_values() {
        assert_eq!(
            format_header_row("Authorization", "Bearer s3cret-token"),
            "\u{1b}[36mAuthorization\u{1b}[0m: ***"
        );
        assert_eq!(
            format_header_row("content-type", "text/plain"),
            "\u{1b}[36mcontent-type\u{1b}[0m: text/plain"
        );
    }

    #[test]
    fn render_redacts_echoed_sensitive_headers() {
        let mut h = HashMap::new();
        h.insert("X-Api-Key".to_string(), "sekrit-abc123".to_string());
        let mut r = sample_response(200, "");
        r.headers = h;
        let out = render(&r, &PanelRenderOptions::default());
        assert!(
            !out.contains("sekrit-abc123"),
            "raw api key leaked through render(): {out}"
        );
        assert!(out.contains(": ***"), "expected a redacted row in: {out}");
    }

    #[test]
    fn header_rows_format_key_value() {
        let row = format_header_row("content-type", "application/json");
        // Painted header name carries ANSI, but the value is plain text after the ": ".
        assert!(row.contains(": application/json"));
        assert!(row.contains("\x1b[36mcontent-type"));
    }

    #[test]
    fn header_map_rendering_sorts_keys() {
        let mut h = HashMap::new();
        h.insert("header_b".to_string(), "2".to_string());
        h.insert("header_a".to_string(), "1".to_string());
        let rendered = render_headers(&h);
        let key_a = rendered.find("header_a").unwrap();
        let key_b = rendered.find("header_b").unwrap();
        assert!(key_a < key_b, "headers should be sorted: {}", rendered);
    }

    #[test]
    fn body_dispatch_by_kind() {
        let (json_out, _) =
            render_body(r#"{"a":1}"#, &HttpResponseBodyKind::Json, true, 10_485_760);
        assert!(json_out.contains("\x1b[34m{"));
        let (xml_out, _) = render_body("<a>x</a>", &HttpResponseBodyKind::Xml, true, 10_485_760);
        assert!(xml_out.contains("\x1b[34m<"));
    }

    #[test]
    fn truncation_suffix_added() {
        let response = sample_response(200, &"x".repeat(64));
        let opts = PanelRenderOptions {
            max_body_bytes: 16,
            ..PanelRenderOptions::default()
        };
        let out = render(&response, &opts);
        assert!(out.contains("truncated"));
    }

    #[test]
    fn json_highlight_colors_keys_and_strings() {
        let out = highlight_json(r#"{"name":"zed","n":2}"#);
        assert!(out.contains("\x1b[36m\"name\"\x1b[0m"));
        assert!(out.contains("\x1b[35m\"zed\"\x1b[0m"));
    }

    #[test]
    fn json_escape_sequences_do_not_break_scanning() {
        let out = highlight_json(r#"{"msg":"say \"hi\" \n \"bye\"","n":1}"#);
        assert!(out.contains("\u{1b}[35m\"say \\\"hi\\\" \\n \\\"bye\\\"\"\u{1b}[0m"));
    }

    #[test]
    fn unquoted_content_passes_through() {
        assert_eq!(highlight_json("just text"), "just text");
        assert_eq!(highlight_json("abc123"), "abc123");
    }

    #[test]
    fn scalar_json_uses_blue_highlighting() {
        let (out, _) = render_body("true", &HttpResponseBodyKind::Json, true, 10_485_760);
        assert!(out.starts_with("\u{1b}[34mtrue\u{1b}[0m"));
    }

    #[test]
    fn scalar_preserves_leading_whitespace() {
        let (out, _) = render_body("  42", &HttpResponseBodyKind::Json, true, 10_485_760);
        assert!(out.starts_with("  \u{1b}[34m42\u{1b}[0m"));
    }

    #[test]
    fn empty_json_body_stays_empty() {
        let (out, _) = render_body("   \n  ", &HttpResponseBodyKind::Json, true, 10_485_760);
        assert_eq!(out, "   \n  ");
    }

    #[test]
    fn status_color_falls_back_to_cyan_outside_ranges() {
        let r = sample_response(99, "");
        assert!(format_status_line(&r, true).contains("\u{1b}[36m"));
        let r6 = sample_response(600, "");
        assert!(format_status_line(&r6, true).contains("\u{1b}[36m"));
    }

    #[test]
    fn tagged_attrs_quote_chars_are_magenta() {
        let out = highlight_xml("<a href=\"https://x\" lang='en'>text</a>");
        assert!(
            out.contains("\u{1b}[35m\"\u{1b}[0mhttps://x\u{1b}[35m\"\u{1b}[0m"),
            "got: {out}"
        );
        assert!(out.contains("\u{1b}[35m'\u{1b}[0men\u{1b}[35m'\u{1b}[0m"));
    }

    #[test]
    fn html_with_self_closed_tag_renders() {
        let out = highlight_html("<img src=\"/a.png\" />");
        assert!(out.contains("\u{1b}[35m\"\u{1b}[0m/a.png\u{1b}[35m\"\u{1b}[0m"));
    }

    #[test]
    fn plain_body_is_unmodified() {
        let (out, truncated) = render_body("hello", &HttpResponseBodyKind::Text, true, 10_485_760);
        assert_eq!(out, "hello");
        assert!(!truncated);
    }

    #[test]
    fn binary_body_placeholder_reports_size() {
        let (out, _) = render_body("abc", &HttpResponseBodyKind::Binary, true, 10_485_760);
        assert!(out.contains("Binary content (3 bytes)"));
    }

    #[test]
    fn body_capped_by_chars_when_exceeding_cap() {
        let (out, truncated) = render_body_as_plain("abcdef", 3);
        assert_eq!(out, "abc");
        assert!(truncated);
        let (exact, t_exact) = render_body_as_plain("abcdef", 6);
        assert_eq!(exact, "abcdef");
        assert!(!t_exact);
    }

    #[test]
    fn render_hides_headers_when_disabled() {
        let mut h = HashMap::new();
        h.insert("X-A".to_string(), "1".to_string());
        let mut r = sample_response(200, "");
        r.headers = h;
        let opts = PanelRenderOptions {
            show_headers: false,
            ..PanelRenderOptions::default()
        };
        let out = render(&r, &opts);
        assert!(!out.contains("X-A"));
    }
}
