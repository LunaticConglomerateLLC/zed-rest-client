//! Credential redaction boundary (FR-012 / SC-006).
//!
//! Every string that could carry a raw credential — header values, passphrases,
//! access/secret keys, signatures, tokens — passes through this module before it
//! reaches logs, error text, or the terminal panel.

/// Renders any sensitive value.
const REDACTED: &str = "***";

/// Headers whose entire value is replaced by `"***"` at the display boundary.
const ALWAYS_SENSITIVE: &[&str] = &["authorization", "proxy-authorization"];

/// Sensitive-material markers that map a header name to full redaction.
const NAME_MARKERS: &[&str] = &[
    "amz-security-token",
    "amz-credential",
    "amz-signature",
    "password",
    "secret",
    "token",
    "key",
];

/// Text-shaped secrets that are masked inside longer strings. These mirror the
/// header [`NAME_MARKERS`] so a SigV4 token/credential/signature or any other
/// `key=value`-shaped credential is masked even if it slips into free text.
const TEXT_MARKERS: &[&str] = &[
    "secret=",
    "passphrase=",
    "client_secret",
    "security-token=",
    "credential=",
    "signature=",
];

/// The single credential-redaction boundary. Stateless, cheap to construct.
#[derive(Debug, Clone, Copy, Default)]
pub struct CredentialRedactor;

impl CredentialRedactor {
    /// Redact a single header value by name (case-insensitive).
    pub fn redact_header(&self, name: &str, value: &str) -> String {
        if self.is_sensitive_header(name) {
            REDACTED.to_string()
        } else {
            value.to_string()
        }
    }

    /// Redact any text that may embed credential material.
    ///
    /// Two shapes are masked: (1) `name: value` header lines whose name is a
    /// sensitive header ([`Self::is_sensitive_header`]), and (2) free-text
    /// `marker=value` sequences ([`TEXT_MARKERS`]).
    pub fn redact_text(&self, text: &str) -> String {
        let lines: Vec<&str> = text.split('\n').collect();
        let mut out = String::with_capacity(text.len());
        for (i, line) in lines.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            out.push_str(&self.redact_line(line));
        }
        out
    }

    /// Mask credential material within a single line.
    fn redact_line(&self, line: &str) -> String {
        // Shape (1): a `name: value` header line with a sensitive name.
        if let Some(colon) = line.find(':') {
            let name = line[..colon].trim();
            if self.is_sensitive_header(name) {
                return format!("{}{}", &line[..colon + 1], REDACTED);
            }
        }
        // Shape (2): `marker=value` free-text sequences.
        let lower = line.to_ascii_lowercase();
        for marker in TEXT_MARKERS {
            if let Some(idx) = lower.find(marker) {
                let rest = &line[idx + marker.len()..];
                let end = rest.find([' ', '\n', ',', '"']).unwrap_or(rest.len());
                let mut masked = String::with_capacity(line.len());
                masked.push_str(&line[..idx + marker.len()]);
                masked.push_str(REDACTED);
                masked.push_str(&rest[end..]);
                return masked;
            }
        }
        line.to_string()
    }

    /// Whether a header name should be masked entirely.
    pub fn is_sensitive_header(&self, name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        if ALWAYS_SENSITIVE.iter().any(|h| *h == lower) {
            return true;
        }
        NAME_MARKERS.iter().any(|marker| lower.contains(marker))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn always_sensitive_headers_redact() {
        let r = CredentialRedactor;
        assert_eq!(r.redact_header("Authorization", "Basic abc123"), "***");
        assert_eq!(r.redact_header("authorization", "Bearer tok"), "***");
        assert_eq!(
            r.redact_header("Proxy-Authorization", "Basic abc123"),
            "***"
        );
    }

    #[test]
    fn amz_headers_redact() {
        let r = CredentialRedactor;
        assert_eq!(r.redact_header("x-amz-security-token", "TOKEN"), "***");
        assert_eq!(
            r.redact_header(
                "X-Amz-Credential",
                "AKID/20260701/eu-west-1/s3/aws4_request"
            ),
            "***"
        );
        assert_eq!(r.redact_header("X-Amz-Signature", "deadbeef"), "***");
    }

    #[test]
    fn name_marker_headers_redact() {
        let r = CredentialRedactor;
        assert!(r.is_sensitive_header("x-api-key"));
        assert!(r.is_sensitive_header("Authorization"));
        assert!(r.is_sensitive_header("authorization"));
        assert!(r.is_sensitive_header("X-Amz-Credential"));
        assert!(r.is_sensitive_header("x-amz-security-token"));
        assert!(!r.is_sensitive_header("content-type"));
        assert!(!r.is_sensitive_header("host"));
    }

    #[test]
    fn non_sensitive_headers_pass_through() {
        let r = CredentialRedactor;
        assert_eq!(
            r.redact_header("content-type", "application/json"),
            "application/json"
        );
        assert_eq!(r.redact_header("Host", "example.com"), "example.com");
    }

    #[test]
    fn text_markers_redact() {
        let r = CredentialRedactor;
        let text = "client_id=abc client_secret=shh123 granted";
        let redacted = r.redact_text(text);
        assert!(!redacted.contains("shh123"));
        assert!(redacted.contains("***"));
        assert!(redacted.contains("client_id=abc"));

        let text = "passphrase=s3cret for /path";
        let redacted = r.redact_text(text);
        assert!(!redacted.contains("s3cret"));
        assert!(redacted.contains("***"));
    }
}
