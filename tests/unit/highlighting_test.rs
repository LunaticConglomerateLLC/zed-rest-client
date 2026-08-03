//! Response body syntax-highlighting tests (User Story 3).
//!
//! Verifies that `Content-Type` is resolved to a [`HttpResponseBodyKind`] and
//! that JSON/XML/HTML bodies render with ANSI highlighting while unknown or
//! missing content types fall back to plain text without error.

extern crate zed_rest_client;

use zed_rest_client::{
    content_type_to_kind, highlight_html, highlight_json, highlight_xml, HttpResponseBodyKind,
};

#[test]
fn json_content_type_resolves_to_json() {
    assert_eq!(
        content_type_to_kind(Some("application/json")),
        HttpResponseBodyKind::Json
    );
    assert_eq!(
        content_type_to_kind(Some("text/json")),
        HttpResponseBodyKind::Json
    );
    assert_eq!(
        content_type_to_kind(Some("application/problem+json")),
        HttpResponseBodyKind::Json
    );
}

#[test]
fn xml_content_type_resolves_to_xml() {
    assert_eq!(
        content_type_to_kind(Some("application/xml")),
        HttpResponseBodyKind::Xml
    );
    assert_eq!(
        content_type_to_kind(Some("text/xml")),
        HttpResponseBodyKind::Xml
    );
    assert_eq!(
        content_type_to_kind(Some("application/xhtml+xml")),
        HttpResponseBodyKind::Xml
    );
}

#[test]
fn html_content_type_resolves_to_html() {
    assert_eq!(
        content_type_to_kind(Some("text/html")),
        HttpResponseBodyKind::Html
    );
}

#[test]
fn missing_or_unknown_content_type_resolves_to_text() {
    assert_eq!(content_type_to_kind(None), HttpResponseBodyKind::Text);
    assert_eq!(
        content_type_to_kind(Some("application/octet-stream")),
        HttpResponseBodyKind::Text
    );
}

#[test]
fn content_type_with_parameters_is_ignored() {
    assert_eq!(
        content_type_to_kind(Some("application/json; charset=utf-8")),
        HttpResponseBodyKind::Json
    );
}

#[test]
fn json_body_gets_highlighted() {
    let out = highlight_json(r#"{"name":"zed","n":2}"#);
    assert!(
        out.contains("\x1b[36m\"name\"\x1b[0m"),
        "json keys cyan: {out}"
    );
    assert!(
        out.contains("\x1b[35m\"zed\"\x1b[0m"),
        "json string values magenta: {out}"
    );
}

#[test]
fn xml_body_gets_highlighted() {
    let out = highlight_xml("<note><to>Tove</to></note>");
    assert!(out.contains("\x1b[34m<"), "xml tags blue: {out}");
}

#[test]
fn html_body_gets_highlighted() {
    let out = highlight_html("<html><body id=\"main\">hi</body></html>");
    assert!(out.contains("\x1b[34m<"), "html tags blue: {out}");
    assert!(out.contains("\x1b[35m"), "html attr values magenta: {out}");
}
