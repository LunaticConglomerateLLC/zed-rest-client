//! Dynamic system variable generators.
//!
//! Produces request-time values for the six `$` variables (US3/FR-006):
//! `$guid`, `$timestamp`, `$datetime [fmt]`, `$randomInt min max`,
//! `$processEnv NAME`, `$dotenv NAME`. All generators are pure; no new crate
//! dependencies (research.md #3/#5).

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// Error returned for a malformed dynamic invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidDynamicArgs {
    /// The full invocation key, e.g. `randomInt 1 100`.
    pub key: String,
    /// Human-readable usage message.
    pub message: String,
}

impl std::fmt::Display for InvalidDynamicArgs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Invalid dynamic variable: {}", self.message)
    }
}

/// Split a raw invocation into generator and space-separated args.
fn parse_args(raw: &str) -> (String, String) {
    match raw.find(' ') {
        Some(idx) => (raw[..idx].to_string(), raw[idx + 1..].trim().to_string()),
        None => (raw.to_string(), String::new()),
    }
}

fn bad_args(key: &str, message: &str) -> InvalidDynamicArgs {
    InvalidDynamicArgs {
        key: key.to_string(),
        message: message.to_string(),
    }
}

/// Resolve a `$generator [args]` invocation.
///
/// `dotenv` carries the parsed workspace `.env` map (used by `$dotenv`);
/// `$processEnv` reads from `std::env` at request time.
pub fn resolve_dynamic(
    raw: &str,
    dotenv: &HashMap<String, String>,
) -> Result<String, InvalidDynamicArgs> {
    let (gen, args) = parse_args(raw);
    match gen.as_str() {
        "$guid" => {
            require_zero_args(&gen, &args)?;
            Ok(generate_uuid_v4())
        }
        "$timestamp" => {
            require_zero_args(&gen, &args)?;
            Ok(SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs().to_string())
                .unwrap_or_default())
        }
        "$datetime" => {
            let fmt = if args.is_empty() {
                "%Y-%m-%dT%H:%M:%SZ".to_string()
            } else {
                strip_quotes(&args)
            };
            let value = chrono::Utc::now().format(&fmt).to_string();
            if value.is_empty() {
                return Err(bad_args(&gen, "datetime format produced empty string"));
            }
            Ok(value)
        }
        "$randomInt" => {
            let parts: Vec<&str> = args.split_whitespace().collect();
            if parts.len() != 2 {
                return Err(bad_args(&gen, "usage: $randomInt min max (both integers)"));
            }
            let min: i64 = parts[0]
                .parse()
                .map_err(|_| bad_args(&gen, "min must be an integer"))?;
            let max: i64 = parts[1]
                .parse()
                .map_err(|_| bad_args(&gen, "max must be an integer"))?;
            if min > max {
                return Err(bad_args(&gen, "min must be <= max"));
            }
            Ok(random_int(min, max).to_string())
        }
        "$processEnv" => {
            if args.is_empty() {
                return Err(bad_args(&gen, "usage: $processEnv NAME"));
            }
            std::env::var(&args)
                .map_err(|_| bad_args(&gen, &format!("environment variable {} is not set", args)))
        }
        "$dotenv" => {
            if args.is_empty() {
                return Err(bad_args(&gen, "usage: $dotenv NAME"));
            }
            dotenv
                .get(&args)
                .cloned()
                .ok_or_else(|| bad_args(&gen, &format!("dotenv variable {} is not set", args)))
        }
        other => Err(bad_args(other, "unknown system variable")),
    }
}

fn require_zero_args(gen: &str, args: &str) -> Result<(), InvalidDynamicArgs> {
    if args.is_empty() {
        Ok(())
    } else {
        Err(bad_args(gen, &format!("{} takes no arguments", gen)))
    }
}

/// Strip surrounding single or double quotes from a CLI-style argument.
fn strip_quotes(s: &str) -> String {
    let trimmed = s.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 {
        let (open, close) = (bytes[0], bytes[bytes.len() - 1]);
        if (open == b'"' && close == b'"') || (open == b'\'' && close == b'\'') {
            return trimmed[1..trimmed.len() - 1].to_string();
        }
    }
    trimmed.to_string()
}

/// Deterministic-format UUIDv4 (research.md #3): 32 hex chars, version `4`
/// nibble and `8/9/a/b` variant nibble, grouped `8-4-4-4-12`.
///
/// Clean-room, no `uuid` crate. Seeded from time + a counter so consecutive
/// calls differ (SC-004/US3 AS1 asserts format + change).
fn generate_uuid_v4() -> String {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let counter = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut s = 0x9e37_79b9_7f4a_7c15u64.wrapping_add(now ^ (now >> 29));
    s = s.wrapping_mul(0xbf58_476d_1ce4_e5b9).wrapping_add(counter);
    s = s.rotate_left(31);
    s = s.wrapping_mul(0x94d0_49bb_1331_11eb);
    let low = s ^ (s >> 33);

    let mut bytes = [0u8; 16];
    bytes[0..8].copy_from_slice(&s.to_be_bytes());
    bytes[8..16].copy_from_slice(&low.to_be_bytes());
    bytes[6] = (bytes[6] & 0x0f) | 0x40; // version 4
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // variant 10xx

    let hex: String = bytes.iter().map(|b| format!("{:02x}", b)).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

fn random_int(min: i64, max: i64) -> i64 {
    let span = (max - min + 1).max(1) as u64;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or_default();
    let mut s = (now ^ (now >> 27)).wrapping_mul(0x2545_f491_4f6c_dd1d);
    s = (s ^ (s >> 33)).wrapping_mul(0x2545_f491_4f6c_dd1d);
    s ^= s >> 33;
    min + ((s % span) as i64)
}
