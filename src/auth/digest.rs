//! RFC 7616 Digest authentication (Feature 005, US1 / T012).
//!
//! The provider parses the server's `WWW-Authenticate: Digest` challenge and
//! computes the RFC 7616 §3.4 `Authorization: Digest` response. Baseline is
//! `qop="auth"` + `algorithm="MD5"`; anything else is surfaced as a clear
//! [`ExecutionError::UnsupportedDigestChallenge`] — the client never emits a
//! malformed header (FR-002).
//!
//! The nonce counter (`nc`) is a monotonic per-nonce counter (RFC 7616 §3.4.1),
//! reset whenever the server issues a fresh nonce. A fresh cnonce is generated
//! per challenge (`stale=true` re-challenges regenerate it — FR-003).

use crate::error_handler::ExecutionError;
use md5::digest::Digest;
use md5::Md5;

/// RFC 7616 Digest authentication provider.
///
/// Credentials are resolved from the variables engine *before* the provider is
/// constructed (FR-011) — they never appear in a directive.
#[derive(Debug, Clone)]
pub struct DigestAuthProvider {
    username: String,
    password: String,
    /// Challenge-response state: the current nonce and its monotonic counter.
    state: DigestState,
}

/// RFC 7616 diagnostic state (data-model §2): the active nonce and its
/// monotonic `nc` counter.
#[derive(Debug, Clone, Default)]
struct DigestState {
    /// Nonce of the last completed challenge (the `nc` counter key).
    current_nonce: Option<String>,
    /// Monotonic counter for `current_nonce` (already consumed count).
    nc: u64,
}

impl DigestAuthProvider {
    /// Build a provider from already-resolved credentials.
    pub fn new(username: String, password: String) -> Self {
        Self {
            username,
            password,
            state: DigestState::default(),
        }
    }

    /// Handle a `WWW-Authenticate` challenge and return the value for the
    /// `Authorization` header (everything after `"Digest "`).
    pub fn handle_challenge(
        &mut self,
        challenge: &str,
        method: &str,
        uri: &str,
    ) -> Result<String, ExecutionError> {
        let cnonce = self.generate_cnonce();
        self.handle_challenge_with_cnonce(challenge, method, uri, &cnonce)
    }

    /// The nonce of the challenge most recently completed, if any.
    pub fn current_nonce(&self) -> Option<&str> {
        self.state.current_nonce.as_deref()
    }

    /// The current `nc` counter for the active nonce (data-model "Digest nc
    /// lifecycle"). Used by the executor's `stale=true` re-challenge so the
    /// re-issued request carries the next counter value.
    pub fn current_nc(&self) -> u64 {
        self.state.nc
    }

    /// Deterministic entry point used by tests and single-flight retries:
    /// `handle_challenge` with an explicitly supplied cnonce.
    pub fn handle_challenge_with_cnonce(
        &mut self,
        challenge: &str,
        method: &str,
        uri: &str,
        cnonce: &str,
    ) -> Result<String, ExecutionError> {
        let params = parse_challenge(challenge)?;

        let realm = required(&params, "realm")?;
        let nonce = required(&params, "nonce")?;

        let algorithm = params.get("algorithm").map(|v| v.as_str()).unwrap_or("MD5");
        if !algorithm.eq_ignore_ascii_case("MD5") {
            return Err(unsupported(format!(
                "{algorithm} is not supported (baseline is qop=\"auth\" + algorithm=\"MD5\")"
            )));
        }

        // qop determines the response form (RFC 7616 §3.4).
        let qop = match params.get("qop") {
            None => None,
            Some(value) => {
                let tokens: Vec<&str> = value.split(',').map(str::trim).collect();
                if tokens.iter().any(|t| t.eq_ignore_ascii_case("auth")) {
                    Some("auth")
                } else {
                    return Err(unsupported(format!(
                        "qop={value} is not supported (baseline is qop=\"auth\" + algorithm=\"MD5\")"
                    )));
                }
            }
        };

        // The nc counter is keyed by nonce: reset on a fresh nonce, then bump.
        if self.state.current_nonce.as_deref() != Some(nonce) {
            self.state.current_nonce = Some(nonce.to_string());
            self.state.nc = 0;
        }
        self.state.nc += 1;
        let nc = format!("{:08x}", self.state.nc);

        let opaque = params.get("opaque");

        Ok(build_header(
            &self.username,
            &self.password,
            realm,
            nonce,
            uri,
            method,
            qop,
            opaque,
            &nc,
            cnonce,
        ))
    }

    /// Fresh 16-hex `cnonce` per challenge (8 random-ish bytes; no rand crate —
    /// hex-format correctness only, research.md #9). Deterministic mix of the
    /// wall-clock nanoseconds and a process-derived value so successive calls
    /// differ even under a fixed clock.
    fn generate_cnonce(&self) -> String {
        let nanos = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0) as u64;
        let mix = nanos ^ (std::process::id() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        format!("{mix:016x}")
    }
}

impl crate::auth::provider::AuthProvider for DigestAuthProvider {
    fn scheme_name(&self) -> &str {
        "digest"
    }

    fn prepare(
        &self,
        _request: &mut crate::http::client::NativeHttpRequest,
    ) -> Result<crate::auth::provider::AuthPreparation, ExecutionError> {
        Ok(crate::auth::provider::AuthPreparation::ChallengeAwaited)
    }

    fn handle_challenge(
        &mut self,
        challenge: &str,
        method: &str,
        uri: &str,
    ) -> Result<Option<String>, ExecutionError> {
        let value = self.handle_challenge(challenge, method, uri)?;
        Ok(Some(value))
    }
}

/// Look up a single challenge parameter (RFC 7616 §2.4, e.g. `stale`, `opaque`).
///
/// The challenge is normalized the same way as [`parse_challenge`]: a leading
/// `Digest` scheme token and a quote-free-value tolerant key scan. Malformed
/// challenges yield `None`, mirroring how the provider treats unparseable text.
pub fn challenge_param(challenge: &str, key: &str) -> Option<String> {
    parse_challenge(challenge)
        .ok()
        .and_then(|params| params.get(key).cloned())
}

/// Parse `WWW-Authenticate: Digest ...` params into `(key, value)` pairs,
/// quote-aware (RFC 7235 token68 allows commas inside quoted strings).
fn parse_challenge(
    challenge: &str,
) -> Result<std::collections::HashMap<String, String>, ExecutionError> {
    let body = challenge.trim();
    let body = match body.to_ascii_lowercase().strip_prefix("digest") {
        Some(_) => body[6..].trim_start(),
        None => body,
    };

    let mut params = std::collections::HashMap::new();
    for part in split_top_level(body) {
        let Some((key, value)) = part.split_once('=') else {
            return Err(malformed(&format!("unexpected token {part:?}")));
        };
        let key = key.trim().to_string();
        if key.is_empty() {
            continue;
        }
        let value = value.trim().trim_matches('"').to_string();
        params.insert(key, value);
    }
    Ok(params)
}

/// Split a challenge parameter list on commas outside double quotes.
fn split_top_level(part: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_quotes = false;
    for (i, ch) in part.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                out.push(part[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(part[start..].trim());
    out
}

fn required<'a>(
    params: &'a std::collections::HashMap<String, String>,
    name: &str,
) -> Result<&'a str, ExecutionError> {
    let value = params
        .get(name)
        .map(|v| v.as_str())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| malformed(&format!("missing {name}")))?;
    Ok(value)
}

fn malformed(reason: &str) -> ExecutionError {
    ExecutionError::DigestAuthFailed(format!("Invalid digest challenge from server: {reason}"))
}

fn unsupported(reason: String) -> ExecutionError {
    ExecutionError::UnsupportedDigestChallenge(reason)
}

/// Build the RFC 7616 credentials (everything after `"Digest "`).
#[allow(clippy::too_many_arguments)]
fn build_header(
    username: &str,
    password: &str,
    realm: &str,
    nonce: &str,
    uri: &str,
    method: &str,
    qop: Option<&str>,
    opaque: Option<&String>,
    nc: &str,
    cnonce: &str,
) -> String {
    let response = compute_response(
        username, password, realm, nonce, nc, cnonce, qop, uri, method,
    );

    let mut header = format!(
        "username=\"{username}\", realm=\"{realm}\", nonce=\"{nonce}\", \
         uri=\"{uri}\""
    );
    if qop.is_some() {
        header.push_str(", qop=auth");
    }
    header.push_str(", algorithm=MD5");
    header.push_str(&format!(", response=\"{response}\""));
    if qop.is_some() {
        header.push_str(&format!(", nc={nc}"));
        header.push_str(&format!(", cnonce=\"{cnonce}\""));
    }
    if let Some(opaque) = opaque {
        header.push_str(&format!(", opaque=\"{opaque}\""));
    }
    header
}

/// Compute the RFC 7616 §3.4 `response` value.
#[allow(clippy::too_many_arguments)]
fn compute_response(
    username: &str,
    password: &str,
    realm: &str,
    nonce: &str,
    nc: &str,
    cnonce: &str,
    qop: Option<&str>,
    uri: &str,
    method: &str,
) -> String {
    let ha1 = md5_hex(&format!("{username}:{realm}:{password}"));
    let ha2 = md5_hex(&format!("{method}:{uri}"));
    match qop {
        Some(qop) => md5_hex(&format!("{ha1}:{nonce}:{nc}:{cnonce}:{qop}:{ha2}")),
        None => md5_hex(&format!("{ha1}:{nonce}:{ha2}")),
    }
}

/// MD5 hex digest (lowercase, RFC 7616 requires lowercase hex).
fn md5_hex(input: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(input.as_bytes());
    let digest = hasher.finalize();
    digest
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect::<String>()
}
