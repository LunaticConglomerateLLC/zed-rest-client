//! Core authentication (US5 / FR-008).
//!
//! Builds `Authorization` headers for Basic (`Basic base64(user:pass)`) and
//! Bearer token schemes from parsed `@auth` directives. Credentials are
//! resolved through the variable resolver at dispatch time and never logged
//! (contracts/auth.md).

use crate::error_handler::ExecutionError;

/// The auth scheme declared for a request by an `@auth` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthDirective {
    /// `@auth basic <username> <password>` — may contain `{{var}}` refs.
    Basic { username: String, password: String },
    /// `@auth bearer <token>` — may contain `{{var}}` refs.
    Bearer { token: String },
    /// `@auth none` — clears any directive.
    None,
}

/// Build the `Authorization` header pair for a directive.
///
/// Credentials are resolved against `scopes` before encoding; an undefined
/// credential blocks execution with [`ExecutionError::UndefinedVariable`]
/// (US5 AS4). Returns `None` for [`AuthDirective::None`].
pub fn build_authorization_header(
    directive: &AuthDirective,
    resolve: impl Fn(&str) -> Option<String>,
) -> Result<Option<(String, String)>, ExecutionError> {
    let header = match directive {
        AuthDirective::None => return Ok(None),
        AuthDirective::Basic { username, password } => {
            let user = resolve_credential("username", username, &resolve)?;
            let pass = resolve_credential("password", password, &resolve)?;
            if !user.is_ascii() || !pass.is_ascii() {
                return Err(ExecutionError::InvalidAuthDirective(
                    "Basic auth requires ASCII username/password.".to_string(),
                ));
            }
            let combined = format!("{}:{}", user, pass);
            format!("Basic {}", base64_encode(combined.as_bytes()))
        }
        AuthDirective::Bearer { token } => {
            let token = resolve_credential("token", token, &resolve)?;
            format!("Bearer {}", token)
        }
    };
    Ok(Some(("Authorization".to_string(), header)))
}

fn resolve_credential(
    label: &str,
    value: &str,
    resolve: &impl Fn(&str) -> Option<String>,
) -> Result<String, ExecutionError> {
    match resolve(value) {
        Some(resolved) => Ok(resolved),
        None => Err(ExecutionError::UndefinedVariable(label.to_string())),
    }
}

/// RFC-4648 standard-alphabet base64 encoder, `=`-padded.
///
/// ~30 lines, pure, no crate dependency (research.md #4). Correctness pinned
/// by the spec example: `admin:s3cret` → `YWRtaW46czNjcmV0`.
pub fn base64_encode(input: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[((n >> 18) & 0x3f) as usize] as char);
        out.push(ALPHABET[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[((n >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[(n & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_reference_vectors() {
        assert_eq!(base64_encode(b"admin:s3cret"), "YWRtaW46czNjcmV0");
        assert_eq!(base64_encode(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"a"), "YQ==");
        assert_eq!(base64_encode(b"ab"), "YWI=");
        assert_eq!(base64_encode(b"abc"), "YWJj");
    }

    #[test]
    fn basic_header_matches_spec_example() {
        let header = build_authorization_header(
            &AuthDirective::Basic {
                username: "admin".to_string(),
                password: "s3cret".to_string(),
            },
            |v| {
                if v.contains("{{") {
                    None
                } else {
                    Some(v.to_string())
                }
            },
        );
        assert_eq!(
            header.unwrap(),
            Some((
                "Authorization".to_string(),
                "Basic YWRtaW46czNjcmV0".to_string()
            ))
        );
    }

    #[test]
    fn bearer_header_resolves_token() {
        let header = build_authorization_header(
            &AuthDirective::Bearer {
                token: "{{token}}".to_string(),
            },
            |v| {
                if v == "{{token}}" {
                    Some("abc123".to_string())
                } else {
                    None
                }
            },
        );
        assert_eq!(
            header.unwrap(),
            Some(("Authorization".to_string(), "Bearer abc123".to_string()))
        );
    }

    #[test]
    fn undefined_credential_blocks() {
        let err = build_authorization_header(
            &AuthDirective::Bearer {
                token: "{{missing}}".to_string(),
            },
            |_| None,
        )
        .unwrap_err();
        assert!(matches!(err, ExecutionError::UndefinedVariable(_)));
    }

    #[test]
    fn none_returns_no_header() {
        assert_eq!(
            build_authorization_header(&AuthDirective::None, |_| None).unwrap(),
            None
        );
    }

    #[test]
    fn non_ascii_basic_rejected() {
        let err = build_authorization_header(
            &AuthDirective::Basic {
                username: "admin".to_string(),
                password: "s3crét".to_string(),
            },
            |v| {
                if v.contains("{{") {
                    None
                } else {
                    Some(v.to_string())
                }
            },
        )
        .unwrap_err();
        assert!(matches!(err, ExecutionError::InvalidAuthDirective(_)));
    }
}
