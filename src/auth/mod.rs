//! Unified authentication providers (Feature 005).
//!
//! The [`AuthProvider`] seam (FR-010) wraps the Feature 4 Basic/Bearer logic from
//! [`crate::variables::auth`] and adds Digest, SSL client-cert, AWS SigV4 and
//! Azure AD providers. Every provider decorates a fully variable-resolved
//! [`NativeHttpRequest`] between resolution and dispatch, and all output funnels
//! through [`CredentialRedactor`] so raw secrets never reach logs.

pub mod aws_credentials;
pub mod aws_sigv4;
pub mod azure_ad;
pub mod client_cert;
pub mod config;
pub mod digest;
pub mod provider;
pub mod redactor;

pub use aws_credentials::{AwsCredentials, CredentialSource};
pub use aws_sigv4::{AwsSigV4AuthProvider, AwsSigningContext};
pub use azure_ad::{AzureAdAuthProvider, AzureToken, AzureTokenCache, AzureTokenTransport};
pub use client_cert::{ClientCertAuthProvider, ClientIdentity};
pub use config::AuthConfig;
pub use digest::DigestAuthProvider;
pub use provider::{AuthPreparation, AuthProvider, DirectiveAuthProvider};
pub use redactor::CredentialRedactor;
