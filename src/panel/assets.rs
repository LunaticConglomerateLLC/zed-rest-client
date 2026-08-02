//! ANSI styling constants for the response panel renderer.
//!
//! No external dependency is used — colors are emitted as inline escape
//! sequences so the extension renders in the terminal panel without JS assets.

/// Reset all attributes.
pub const RESET: &str = "\x1b[0m";

/// Bold/green — successful (2xx) status text.
pub const GREEN: &str = "\x1b[1;32m";
/// Bold/yellow — redirect (3xx) status text.
pub const YELLOW: &str = "\x1b[1;33m";
/// Bold/red — client/server error (4xx/5xx) status text.
pub const RED: &str = "\x1b[1;31m";
/// Cyan — informational text (headers, timing).
pub const CYAN: &str = "\x1b[36m";
/// Dim/gray — muted hints and truncation suffixes.
pub const DIM: &str = "\x1b[2m";
/// Blue — structural tokens for JSON/XML/HTML highlighting.
pub const BLUE: &str = "\x1b[34m";
/// Magenta — string tokens for JSON/XML/HTML highlighting.
pub const MAGENTA: &str = "\x1b[35m";

/// Wrap `text` in `color`, followed by a reset.
pub fn painted(color: &str, text: &str) -> String {
    format!("{}{}{}", color, text, RESET)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn painted_wraps_and_resets() {
        assert_eq!(painted(GREEN, "OK"), "\x1b[1;32mOK\x1b[0m");
    }

    #[test]
    fn constants_preserve_terminal_sequences() {
        assert_eq!(RESET, "\x1b[0m");
        assert_eq!(CYAN, "\x1b[36m");
        assert_eq!(DIM, "\x1b[2m");
    }
}
