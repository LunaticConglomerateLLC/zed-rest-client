//! The [`AuthProvider`] seam (FR-010) and its built-in Feature 4 adapters.
//!
//! The trait wraps [`crate::variables::auth::build_authorization_header`] so the
//! existing Basic/Bearer behavior and its Feature 004 tests stay byte-identical,
//! while new schemes register additional providers.

use crate::error_handler::ExecutionError;
use crate::http::client::NativeHttpRequest;
use crate::variables::auth::{build_authorization_header, AuthDirective};

/// How the executor should act after [`AuthProvider::prepare`].
///
/// `ChallengeAwaited` is produced by Digest providers: the request must be
/// dispatched unauthenticated first, then re-prepared once the `WWW-Authenticate`
/// challenge is observed (max one automatic retry per challenge).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthPreparation {
    /// The request is fully decorated and may be dispatched once.
    Ready,
    /// Dispatch unauthenticated, then re-prepare on the server challenge.
    ChallengeAwaited,
}

/// A scheme that decorates a fully variable-resolved request before dispatch.
pub trait AuthProvider {
    /// Scheme name for diagnostics and provider registration.
    fn scheme_name(&self) -> &str;
    /// Decorate `request` in place, or signal a challenge-aware retry flow.
    fn prepare(&self, request: &mut NativeHttpRequest) -> Result<AuthPreparation, ExecutionError>;
    /// Compute credentials from a server challenge (challenge-aware schemes).
    ///
    /// Returns the value for the `Authorization` header. The default
    /// implementation ignores challenges — only Digest overrides this.
    fn handle_challenge(
        &mut self,
        _challenge: &str,
        _method: &str,
        _uri: &str,
    ) -> Result<Option<String>, ExecutionError> {
        Ok(None)
    }
}

/// Basic/Bearer adapter wrapping the Feature 4 directive logic
/// (`src/variables/auth.rs`). Credentials arrive already resolved from the
/// variables engine, so the resolver closure is the identity function.
#[derive(Debug, Clone)]
pub struct DirectiveAuthProvider {
    directive: AuthDirective,
}

impl DirectiveAuthProvider {
    /// Build the adapter from a parsed `@auth` directive.
    pub fn from_directive(directive: AuthDirective) -> Self {
        Self { directive }
    }
}

impl AuthProvider for DirectiveAuthProvider {
    fn scheme_name(&self) -> &str {
        match self.directive {
            AuthDirective::Basic { .. } => "basic",
            AuthDirective::Bearer { .. } => "bearer",
            AuthDirective::None => "none",
        }
    }

    fn prepare(&self, request: &mut NativeHttpRequest) -> Result<AuthPreparation, ExecutionError> {
        let header = build_authorization_header(&self.directive, |v| Some(v.to_string()))?;
        if let Some((name, value)) = header {
            request
                .headers
                .retain(|(existing, _)| !existing.eq_ignore_ascii_case(&name));
            request.headers.push((name, value));
        }
        Ok(AuthPreparation::Ready)
    }
}
