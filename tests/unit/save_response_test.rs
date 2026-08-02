//! Save-response helper tests (User Story 6).
//!
//! Verifies that the Content-Type-derived extension and the timestamped default
//! filename are produced correctly so a saved body can be written to disk.

extern crate zed_rest_client;

use zed_rest_client::{extension_for_kind, suggest_save_filename, HttpResponseBodyKind};

#[test]
fn extension_matches_each_body_kind() {
    assert_eq!(extension_for_kind(&HttpResponseBodyKind::Json), ".json");
    assert_eq!(extension_for_kind(&HttpResponseBodyKind::Xml), ".xml");
    assert_eq!(extension_for_kind(&HttpResponseBodyKind::Html), ".html");
    assert_eq!(extension_for_kind(&HttpResponseBodyKind::Text), ".txt");
    assert_eq!(extension_for_kind(&HttpResponseBodyKind::Binary), ".txt");
}

#[test]
fn default_filename_contains_timestamp() {
    let name = suggest_save_filename(&HttpResponseBodyKind::Json, 1_700_000_000);
    assert_eq!(name, "response-1700000000.json");
}

#[test]
fn default_filename_uses_extension_from_kind() {
    let xml = suggest_save_filename(&HttpResponseBodyKind::Xml, 5);
    assert!(xml.ends_with(".xml"), "{xml}");
    let text = suggest_save_filename(&HttpResponseBodyKind::Text, 6);
    assert!(text.ends_with(".txt"), "{text}");
}
