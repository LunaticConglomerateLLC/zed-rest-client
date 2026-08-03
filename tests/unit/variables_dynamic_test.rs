//! Unit tests for dynamic variable generators (T024/T025).
//!
//! Written test-first per the TDD mandate, driving
//! `resolve_dynamic` for all six generators.

extern crate zed_rest_client;

use std::collections::HashMap;

use zed_rest_client::variables::dynamic::{resolve_dynamic, InvalidDynamicArgs};

fn empty_dotenv() -> HashMap<String, String> {
    HashMap::new()
}

#[test]
fn test_guid_format_is_uuid_v4() {
    let value = resolve_dynamic("$guid", &empty_dotenv()).unwrap();
    let re = regex_like_uuid_check(&value);
    assert!(re);
}

fn regex_like_uuid_check(value: &str) -> bool {
    let parts: Vec<&str> = value.split('-').collect();
    if parts.len() != 5 {
        return false;
    }
    if parts[0].len() != 8 || parts[1].len() != 4 || parts[2].len() != 4 {
        return false;
    }
    if parts[3].len() != 4 || parts[4].len() != 12 {
        return false;
    }
    if !parts[2].chars().next().map(|c| c == '4').unwrap_or(false) {
        return false;
    }
    value.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

#[test]
fn test_guid_changes_between_calls() {
    let a = resolve_dynamic("$guid", &empty_dotenv()).unwrap();
    let b = resolve_dynamic("$guid", &empty_dotenv()).unwrap();
    assert_ne!(a, b);
}

#[test]
fn test_timestamp_within_five_seconds_of_now() {
    let value: u64 = resolve_dynamic("$timestamp", &empty_dotenv())
        .unwrap()
        .parse()
        .unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert!(now.abs_diff(value) <= 5);
}

#[test]
fn test_datetime_defaults_to_iso8601() {
    let value = resolve_dynamic("$datetime", &empty_dotenv()).unwrap();
    assert_eq!(value.len(), 20);
    assert!(value.ends_with('Z'));
    assert!(
        chrono::DateTime::parse_from_rfc3339(&value).is_ok(),
        "expected RFC3339/ISO-8601, got {value}"
    );
}

#[test]
fn test_datetime_custom_format() {
    let value = resolve_dynamic("$datetime dd/MM/yyyy", &empty_dotenv()).unwrap();
    // dd/MM/yyyy == 8 chars.
    assert_eq!(value.len(), 10);
    assert_eq!(value.chars().filter(|&c| c == '/').count(), 2);
}

#[test]
fn test_random_int_within_inclusive_range() {
    let value: i64 = resolve_dynamic("$randomInt 1 100", &empty_dotenv())
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=100).contains(&value));
}

#[test]
fn test_random_int_min_equals_max() {
    let value: i64 = resolve_dynamic("$randomInt 42 42", &empty_dotenv())
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(value, 42);
}

#[test]
fn test_random_int_rejects_wrong_arg_count() {
    let err = resolve_dynamic("$randomInt 1", &empty_dotenv()).unwrap_err();
    assert!(err.message.contains("usage"));
}

#[test]
fn test_random_int_rejects_non_integer_args() {
    let err = resolve_dynamic("$randomInt a b", &empty_dotenv()).unwrap_err();
    assert_eq!(err.message, "min must be an integer");
}

#[test]
fn test_random_int_rejects_inverted_range() {
    let err = resolve_dynamic("$randomInt 10 1", &empty_dotenv()).unwrap_err();
    assert_eq!(err.message, "min must be <= max");
}

#[test]
fn test_guid_rejects_arguments() {
    let err = resolve_dynamic("$guid extra", &empty_dotenv()).unwrap_err();
    assert!(err.message.contains("takes no arguments"));
}

#[test]
fn test_process_env_resolves_real_path() {
    let value = resolve_dynamic("$processEnv PATH", &empty_dotenv()).unwrap();
    assert!(!value.is_empty());
}

#[test]
fn test_process_env_missing_variable_is_error() {
    let err = resolve_dynamic("$processEnv NO_SUCH_VAR_XYZ", &empty_dotenv()).unwrap_err();
    assert!(err.message.contains("NO_SUCH_VAR_XYZ"));
}

#[test]
fn test_process_env_requires_name() {
    let err = resolve_dynamic("$processEnv", &empty_dotenv()).unwrap_err();
    assert!(err.message.contains("usage"));
}

#[test]
fn test_dotenv_resolves_from_map() {
    let mut map = HashMap::new();
    map.insert("SECRET".to_string(), "shh".to_string());
    assert_eq!(
        resolve_dynamic("$dotenv SECRET", &map).unwrap(),
        "shh".to_string()
    );
}

#[test]
fn test_dotenv_missing_is_error() {
    let err = resolve_dynamic("$dotenv MISSING", &empty_dotenv()).unwrap_err();
    assert!(err.message.contains("MISSING"));
}

#[test]
fn test_unknown_generator_is_error() {
    let err: InvalidDynamicArgs = resolve_dynamic("$frobnicate", &empty_dotenv()).unwrap_err();
    assert_eq!(err.message, "unknown system variable");
}
