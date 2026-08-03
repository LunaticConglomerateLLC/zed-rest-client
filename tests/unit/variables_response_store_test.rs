//! Unit tests for the response-variable store and JSON extraction (T029).
//!
//! Written test-first per the TDD mandate, driving `extract_by_path` and
//! `ResponseVariableStore`.

extern crate zed_rest_client;

use zed_rest_client::variables::response_store::{
    extract_by_path, CaptureDef, ResponseVariableStore,
};
use zed_rest_client::ExecutionError;

#[test]
fn test_extract_dotted_root_field() {
    assert_eq!(
        extract_by_path(r#"{"token":"abc"}"#, "token").unwrap(),
        "abc"
    );
}

#[test]
fn test_extract_nested_dotted_field() {
    let body = r#"{"data":{"user":{"name":"ada"}}}"#;
    assert_eq!(extract_by_path(body, "data.user.name").unwrap(), "ada");
}

#[test]
fn test_extract_array_index() {
    let body = r#"{"items":[{"id":1},{"id":2}]}"#;
    assert_eq!(extract_by_path(body, "items[1].id").unwrap(), "2");
}

#[test]
fn test_extract_array_of_scalars() {
    let body = r#"["a","b","c"]"#;
    assert_eq!(extract_by_path(body, "[2]").unwrap(), "c");
}

#[test]
fn test_extract_non_string_coerced() {
    let body = r#"{"count":3,"flag":true,"nested":{"a":[1,2]}}"#;
    assert_eq!(extract_by_path(body, "count").unwrap(), "3");
    assert_eq!(extract_by_path(body, "flag").unwrap(), "true");
    assert_eq!(extract_by_path(body, "nested").unwrap(), r#"{"a":[1,2]}"#);
    assert_eq!(extract_by_path(body, "nested.a[0]").unwrap(), "1");
    assert_eq!(extract_by_path(body, "nested.a[1]").unwrap(), "2");
}

#[test]
fn test_extract_missing_path_is_extraction_failure() {
    let err = extract_by_path(r#"{"token":"abc"}"#, "nope").unwrap_err();
    assert!(matches!(err, ExecutionError::ExtractionFailure(_)));
}

#[test]
fn test_extract_non_json_body_is_extraction_failure() {
    let err = extract_by_path("not json", "token").unwrap_err();
    assert!(matches!(err, ExecutionError::ExtractionFailure(_)));
}

#[test]
fn test_store_captures_and_serves_values() {
    let mut store = ResponseVariableStore::new();
    store.register_captures(
        "file-a",
        vec![
            CaptureDef {
                name: "token".to_string(),
                path: "token".to_string(),
            },
            CaptureDef {
                name: "user".to_string(),
                path: "user.name".to_string(),
            },
        ],
    );
    store
        .capture_from_response("file-a", r#"{"token":"abc","user":{"name":"ada"}}"#)
        .unwrap();
    assert_eq!(store.get("file-a", "token"), Some("abc"));
    assert_eq!(store.get("file-a", "user"), Some("ada"));
    assert_eq!(store.get("file-a", "nope"), None);
}

#[test]
fn test_store_is_per_file() {
    let mut store = ResponseVariableStore::new();
    store.register_captures(
        "file-a",
        vec![CaptureDef {
            name: "t".to_string(),
            path: "t".to_string(),
        }],
    );
    store.register_captures(
        "file-b",
        vec![CaptureDef {
            name: "u".to_string(),
            path: "u".to_string(),
        }],
    );
    store
        .capture_from_response("file-a", r#"{"t":"1"}"#)
        .unwrap();
    store
        .capture_from_response("file-b", r#"{"u":"2"}"#)
        .unwrap();
    assert_eq!(store.get("file-a", "t"), Some("1"));
    assert_eq!(store.get("file-b", "u"), Some("2"));
    assert_eq!(store.get("file-b", "t"), None);
}

#[test]
fn test_store_duplicate_name_last_wins() {
    let mut store = ResponseVariableStore::new();
    store.register_captures(
        "file-a",
        vec![
            CaptureDef {
                name: "x".to_string(),
                path: "x".to_string(),
            },
            CaptureDef {
                name: "x".to_string(),
                path: "y".to_string(),
            },
        ],
    );
    store
        .capture_from_response("file-a", r#"{"x":"first","y":"second"}"#)
        .unwrap();
    assert_eq!(store.get("file-a", "x"), Some("second"));
}

#[test]
fn test_store_partial_failure_aborts() {
    let mut store = ResponseVariableStore::new();
    store.register_captures(
        "file-a",
        vec![
            CaptureDef {
                name: "ok".to_string(),
                path: "ok".to_string(),
            },
            CaptureDef {
                name: "bad".to_string(),
                path: "missing".to_string(),
            },
        ],
    );
    let err = store
        .capture_from_response("file-a", r#"{"ok":"y"}"#)
        .unwrap_err();
    assert!(matches!(err, ExecutionError::ExtractionFailure(_)));
    // Partial captures are retained.
    assert_eq!(store.get("file-a", "ok"), Some("y"));
}

#[test]
fn test_store_clear_file_and_clear_all() {
    let mut store = ResponseVariableStore::new();
    store.register_captures(
        "file-a",
        vec![CaptureDef {
            name: "t".to_string(),
            path: "t".to_string(),
        }],
    );
    store
        .capture_from_response("file-a", r#"{"t":"1"}"#)
        .unwrap();
    store.clear_file("file-a");
    assert_eq!(store.get("file-a", "t"), None);
    assert!(store.captures_for("file-a").is_empty());

    store.register_captures(
        "file-a",
        vec![CaptureDef {
            name: "t".to_string(),
            path: "t".to_string(),
        }],
    );
    store
        .capture_from_response("file-a", r#"{"t":"2"}"#)
        .unwrap();
    store.clear_all();
    assert_eq!(store.get("file-a", "t"), None);
}

#[test]
fn test_captures_for_returns_definitions() {
    let mut store = ResponseVariableStore::new();
    store.register_captures(
        "file-a",
        vec![CaptureDef {
            name: "t".to_string(),
            path: "token".to_string(),
        }],
    );
    let defs = store.captures_for("file-a");
    assert_eq!(defs.len(), 1);
    assert_eq!(defs[0].name, "t");
    assert_eq!(defs[0].path, "token");
}

#[test]
fn test_capture_without_registration_is_noop() {
    let mut store = ResponseVariableStore::new();
    store
        .capture_from_response("file-a", r#"{"t":"1"}"#)
        .unwrap();
    assert_eq!(store.get("file-a", "t"), None);
}

/// T042: quoted `["key"]` segments extract like dotted fields.
#[test]
fn test_extract_quoted_key_segments() {
    let body = r#"{"weird key":"v","items":{"name":"x"}}"#;
    assert_eq!(extract_by_path(body, r#"["weird key"]"#).unwrap(), "v");
    assert_eq!(extract_by_path(body, r#"items["name"]"#).unwrap(), "x");
}

/// T042: a JSON `null` value yields an extraction failure (never "null").
#[test]
fn test_extract_null_value_is_failure() {
    let err = extract_by_path(r#"{"x":null}"#, "x").unwrap_err();
    assert!(matches!(err, ExecutionError::ExtractionFailure(_)));
}
