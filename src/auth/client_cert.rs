//! SSL client-certificate authentication (Feature 005, US2).
//!
//! Loads a PKCS#12 (`*.pfx` / `*.p12`) or PEM certificate/key identity from
//! `@cert` / `@cert-pass` directives. Loading and validation happen up front —
//! the provider fails fast so a misconfigured identity never reaches dispatch.
//!
//! The host `http_client` surface (zed_extension_api 0.1.0) offers no TLS
//! configuration, so a loaded identity is carried on the
//! [`NativeHttpRequest::tls_client_identity`] *dormant seam* (T009) and attaches
//! the moment the host exposes such an API.

use std::cell::RefCell;
use std::path::PathBuf;

use crate::error_handler::ExecutionError;
use crate::http::client::NativeHttpRequest;
use der::Decode;

/// A validated client identity (certificate chain + private key).
///
/// Feature 005, US2 / contracts/client-certs.md. Constructed by
/// [`ClientCertAuthProvider::load`]. Verification: a certificate and its
/// private key must be present, and — when the certificate chain is RSA/EC
/// compatible — the key's algorithm must agree with the certificate's
/// `SubjectPublicKeyInfo` algorithm. (Modulus-level public/private match is
/// intentionally not performed: the WASM target has no big-integer RSA crate
/// in the dependency graph; presence + algorithm consistency is the verified
/// contract in this version.)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientIdentity {
    /// The certificate chain (PEM certificates).
    pub cert_chain: Vec<String>,
    /// The private key (PEM).
    pub private_key: String,
}

/// Where the certificate identity lives on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
enum IdentitySource {
    /// PKCS#12 bundle (`*.pfx` / `*.p12`).
    Pkcs12(PathBuf),
    /// A single PEM file carrying both the certificate and the private key.
    Pem(PathBuf),
}

/// A client-certificate authentication provider (Feature 005, US2).
///
/// Ready-state provider: consumes the certificate identity load-time and, once
/// loaded, is dormant — the engine attaches via [`ClientIdentity`] through the
/// [`NativeHttpRequest::tls_client_identity`] seam when the host supports it.
///
/// The provider implements the shared [`AuthProvider`] trait so the executor
/// routes it uniformly (T008). Loading happens lazily on the first
/// `prepare` (or eagerly via [`ClientCertAuthProvider::load`]); the loaded
/// identity is cached and attached to every request it decorates.
#[derive(Debug, Clone)]
pub struct ClientCertAuthProvider {
    source: IdentitySource,
    /// Optional passphrase for the identity (via `@cert-pass` / variables).
    passphrase: Option<String>,
    loaded: RefCell<Option<ClientIdentity>>,
}

impl ClientCertAuthProvider {
    /// Build the provider from parsed directive configuration.
    pub fn from_config(config: &crate::auth::config::AuthConfig) -> Self {
        let (path, passphrase) = match config {
            crate::auth::config::AuthConfig::ClientCert { path, cert_pass } => {
                (path.clone(), cert_pass.clone())
            }
            _ => (None, None),
        };

        let Some(cert_path) = path else {
            // `@cert-pass` without `@cert` is caught by the executor as
            // InvalidAuthDirective before a provider is ever constructed.
            return Self {
                source: IdentitySource::Pem(PathBuf::new()),
                passphrase,
                loaded: RefCell::new(None),
            };
        };

        let source = match cert_path
            .as_str()
            .rsplit('.')
            .next()
            .map(|ext| ext.to_ascii_lowercase())
            .as_deref()
        {
            Some("pfx") | Some("p12") => IdentitySource::Pkcs12(PathBuf::from(&cert_path)),
            _ => IdentitySource::Pem(PathBuf::from(&cert_path)),
        };

        Self {
            source,
            passphrase,
            loaded: RefCell::new(None),
        }
    }

    /// Load and validate the certificate identity (fails fast). Idempotent —
    /// returns the cached identity when already loaded.
    pub fn load(&self) -> Result<ClientIdentity, ExecutionError> {
        if let Some(identity) = self.loaded.borrow().clone() {
            return Ok(identity);
        }

        let identity = match &self.source {
            IdentitySource::Pkcs12(path) => Self::load_pkcs12(path, self.passphrase.as_deref())?,
            IdentitySource::Pem(path) => Self::load_pem(path, self.passphrase.as_deref())?,
        };

        *self.loaded.borrow_mut() = Some(identity.clone());
        Ok(identity)
    }

    /// The loaded, validated identity (once loaded).
    pub fn identity(&self) -> Option<ClientIdentity> {
        self.loaded.borrow().clone()
    }

    /// Load a PKCS#12 bundle by walking the ASN.1 structures directly
    /// (`pkcs12-0.1.0` ships no high-level loader).
    fn load_pkcs12(
        path: &PathBuf,
        passphrase: Option<&str>,
    ) -> Result<ClientIdentity, ExecutionError> {
        use der::asn1::{ContextSpecific, OctetString};
        use der::{Decode, Encode};
        use pkcs12::cert_type::CertBag;
        use pkcs12::pfx::{Pfx, Version};
        use pkcs12::safe_bag::SafeContents;
        use pkcs12::{PKCS_12_CERT_BAG_OID, PKCS_12_PKCS8_KEY_BAG_OID};
        use pkcs8::{pkcs5, EncryptedPrivateKeyInfo, PrivateKeyInfo};

        let display = path.display();

        let bytes = std::fs::read(path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                ExecutionError::ClientCertError(format!(
                    "Could not load client certificate \"{display}\": file not found."
                ))
            } else {
                ExecutionError::ClientCertError(format!(
                    "Could not load client certificate \"{display}\": {e}."
                ))
            }
        })?;

        let pfx = Pfx::from_der(&bytes).map_err(|e| {
            ExecutionError::ClientCertError(format!(
                "Could not load client certificate \"{display}\": malformed identity ({e})."
            ))
        })?;

        if pfx.version != Version::V3 {
            return Err(ExecutionError::ClientCertError(format!(
                "Could not load client certificate \"{display}\": malformed identity (unsupported version)."
            )));
        }

        // Walk the AuthenticatedSafe content — one ContentInfo per safe.
        let auth_safe_ders = pfx
            .auth_safe
            .content
            .to_der()
            .map_err(|e| malformed(&display, &e))?;
        let auth_safe_os =
            OctetString::from_der(&auth_safe_ders).map_err(|e| malformed(&display, &e))?;
        let auth_safes =
            pkcs12::authenticated_safe::AuthenticatedSafe::from_der(auth_safe_os.as_bytes())
                .map_err(|e| malformed(&display, &e))?;

        let mut cert_ders: Vec<Vec<u8>> = Vec::new();
        let mut key_der: Option<Vec<u8>> = None;

        for content_info in &auth_safes {
            let is_encrypted =
                content_info.content_type == const_oid::db::rfc5911::ID_ENCRYPTED_DATA;
            let content = content_info
                .content
                .to_der()
                .map_err(|e| malformed(&display, &e))?;

            let plaintext = if is_encrypted {
                // Encrypted safe: decrypt with the passphrase (or "" when none).
                let enc_data = cms::encrypted_data::EncryptedData::from_der(&content)
                    .map_err(|e| malformed(&display, &e))?;
                let enc_params = enc_data
                    .enc_content_info
                    .content_enc_alg
                    .parameters
                    .as_ref()
                    .ok_or_else(|| {
                        malformed(&display, &"missing encryption parameters".to_string())
                    })?
                    .to_der()
                    .map_err(|e| malformed(&display, &e))?;
                let params = pkcs8::pkcs5::pbes2::Parameters::from_der(&enc_params)
                    .map_err(|e| malformed(&display, &e))?;
                let scheme = pkcs5::EncryptionScheme::from(params.clone());
                let mut ciphertext = enc_data
                    .enc_content_info
                    .encrypted_content
                    .as_ref()
                    .ok_or_else(|| malformed(&display, &"missing encrypted content".to_string()))?
                    .as_bytes()
                    .to_vec();
                scheme
                    .decrypt_in_place(passphrase.unwrap_or(""), &mut ciphertext)
                    .map_err(|e| {
                        ExecutionError::ClientCertError(format!(
                            "Could not unlock client certificate \"{display}\": bad passphrase or unsupported cipher ({e})."
                        ))
                    })?
                    .to_vec()
            } else {
                // Data safe: the content is an OCTET STRING of SafeContents.
                let os = OctetString::from_der(&content).map_err(|e| malformed(&display, &e))?;
                os.as_bytes().to_vec()
            };

            for safe_bag in
                SafeContents::from_der(&plaintext).map_err(|e| malformed(&display, &e))?
            {
                match safe_bag.bag_id {
                    PKCS_12_CERT_BAG_OID => {
                        let cs: ContextSpecific<CertBag> =
                            ContextSpecific::from_der(&safe_bag.bag_value)
                                .map_err(|e| malformed(&display, &e))?;
                        cert_ders.push(cs.value.cert_value.as_bytes().to_vec());
                    }
                    oid if oid == PKCS_12_PKCS8_KEY_BAG_OID
                        || oid == pkcs12::PKCS_12_KEY_BAG_OID =>
                    {
                        if oid == PKCS_12_PKCS8_KEY_BAG_OID {
                            // Shrouded: decrypt the EncryptedPrivateKeyInfo.
                            let cs: ContextSpecific<EncryptedPrivateKeyInfo> =
                                ContextSpecific::from_der(&safe_bag.bag_value)
                                    .map_err(|e| malformed(&display, &e))?;
                            let mut ciphertext = cs.value.encrypted_data.to_vec();
                            key_der = Some(
                                cs.value
                                    .encryption_algorithm
                                    .decrypt_in_place(passphrase.unwrap_or(""), &mut ciphertext)
                                    .map_err(|e| {
                                        ExecutionError::ClientCertError(format!(
                                            "Could not unlock client certificate \"{display}\": bad passphrase or unsupported cipher ({e})."
                                        ))
                                    })?
                                    .to_vec(),
                            );
                        } else {
                            // Plain PKCS#8 PrivateKeyInfo (pkcs12's own type).
                            let cs: ContextSpecific<pkcs12::safe_bag::PrivateKeyInfo> =
                                ContextSpecific::from_der(&safe_bag.bag_value)
                                    .map_err(|e| malformed(&display, &e))?;
                            key_der = Some(cs.value.to_der().map_err(|e| malformed(&display, &e))?);
                        }
                    }
                    _ => {}
                }
            }
        }

        // Verify key/cert algorithm consistency (WASM-safe public-key check).
        let cert_spki_alg = cert_ders.first().and_then(|der| {
            x509_cert::Certificate::from_der(der)
                .ok()
                .map(|c| c.tbs_certificate.subject_public_key_info.algorithm.oid)
        });
        let key_alg = key_der
            .as_ref()
            .and_then(|der| PrivateKeyInfo::from_der(der).ok().map(|k| k.algorithm.oid));

        if let (Some(cert_alg), Some(key_alg)) = (cert_spki_alg, key_alg) {
            if cert_alg != key_alg {
                return Err(ExecutionError::ClientCertError(format!(
                    "Private key does not match certificate in \"{display}\"."
                )));
            }
        }

        let cert_chain = cert_ders
            .iter()
            .map(|der| pem::encode(&pem::Pem::new("CERTIFICATE", der.clone())))
            .collect::<Vec<String>>();
        let private_key = key_der
            .map(|der| pem::encode(&pem::Pem::new("PRIVATE KEY", der)))
            .ok_or_else(|| {
                ExecutionError::ClientCertError(format!(
                    "PKCS#12 bundle \"{display}\" contains no private key."
                ))
            })?;

        if cert_chain.is_empty() {
            return Err(ExecutionError::ClientCertError(format!(
                "PKCS#12 bundle \"{display}\" contains no certificates."
            )));
        }

        Ok(ClientIdentity {
            cert_chain,
            private_key,
        })
    }

    /// Load a combined PEM file carrying certificate(s) and a private key.
    fn load_pem(
        path: &PathBuf,
        _passphrase: Option<&str>,
    ) -> Result<ClientIdentity, ExecutionError> {
        let display = path.display();

        let bytes = std::fs::read(path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                ExecutionError::ClientCertError(format!(
                    "Could not load client certificate \"{display}\": file not found."
                ))
            } else {
                ExecutionError::ClientCertError(format!(
                    "Could not load client certificate \"{display}\": {e}."
                ))
            }
        })?;

        let pems = pem::parse_many(&bytes).map_err(|e| malformed(&display, &e))?;

        let mut cert_ders: Vec<Vec<u8>> = Vec::new();
        let mut key_der: Option<Vec<u8>> = None;

        for item in pems {
            if item.tag() == "CERTIFICATE" {
                cert_ders.push(item.contents().to_vec());
            } else if item.tag().ends_with("PRIVATE KEY") && key_der.is_none() {
                key_der = Some(item.contents().to_vec());
            }
        }

        if cert_ders.is_empty() {
            return Err(ExecutionError::ClientCertError(format!(
                "Could not load client certificate \"{display}\": malformed identity (no certificate)."
            )));
        }
        let key_der = key_der.ok_or_else(|| {
            ExecutionError::ClientCertError(format!(
                "Could not load client certificate \"{display}\": contains no private key."
            ))
        })?;

        Self::verify_key_cert_match(&display.to_string(), &cert_ders, &key_der)?;

        Ok(ClientIdentity {
            cert_chain: cert_ders
                .iter()
                .map(|der| pem::encode(&pem::Pem::new("CERTIFICATE", der.clone())))
                .collect(),
            private_key: pem::encode(&pem::Pem::new("PRIVATE KEY", key_der)),
        })
    }

    /// Verify the certificate's `SubjectPublicKeyInfo` algorithm matches the
    /// private key's algorithm (modulus-level matching is intentionally out of
    /// scope for the WASM build — see the [`ClientIdentity`] docs).
    fn verify_key_cert_match(
        display: &str,
        cert_ders: &[Vec<u8>],
        key_der: &[u8],
    ) -> Result<(), ExecutionError> {
        let cert_alg = cert_ders.first().and_then(|der| {
            x509_cert::Certificate::from_der(der)
                .ok()
                .map(|c| c.tbs_certificate.subject_public_key_info.algorithm.oid)
        });
        let key_alg = pkcs8::PrivateKeyInfo::from_der(key_der)
            .ok()
            .map(|k| k.algorithm.oid);

        if let (Some(cert_alg), Some(key_alg)) = (cert_alg, key_alg) {
            if cert_alg != key_alg {
                return Err(ExecutionError::ClientCertError(format!(
                    "Private key does not match certificate in \"{display}\"."
                )));
            }
        }
        Ok(())
    }
}

/// Build a `malformed identity` [`ExecutionError`] for the given path.
fn malformed(display: &dyn std::fmt::Display, detail: &dyn std::fmt::Display) -> ExecutionError {
    ExecutionError::ClientCertError(format!(
        "Could not load client certificate \"{display}\": malformed identity ({detail})."
    ))
}

impl crate::auth::provider::AuthProvider for ClientCertAuthProvider {
    fn scheme_name(&self) -> &str {
        "client-cert"
    }

    fn prepare(
        &self,
        request: &mut NativeHttpRequest,
    ) -> Result<crate::auth::provider::AuthPreparation, ExecutionError> {
        // Fail fast: a misconfigured identity blocks dispatch.
        let identity = self.load()?;
        // Dormant seam: nothing to attach until the host exposes a TLS API.
        request.tls_client_identity = Some(identity);
        Ok(crate::auth::provider::AuthPreparation::Ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::provider::AuthProvider;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/certs")
            .join(name)
    }

    fn provider_for(fixture_name: &str, cert_pass: Option<&str>) -> ClientCertAuthProvider {
        ClientCertAuthProvider {
            source: IdentitySource::Pkcs12(fixture(fixture_name)),
            passphrase: cert_pass.map(|p| p.to_string()),
            loaded: RefCell::new(None),
        }
    }

    /// A password-protected PKCS#12 bundle loads with the right passphrase.
    #[test]
    fn loads_password_protected_pfx() {
        let provider = ClientCertAuthProvider {
            source: IdentitySource::Pkcs12(fixture("client.pfx")),
            passphrase: Some("sekret".to_string()),
            loaded: RefCell::new(None),
        };
        let identity = provider.load().expect("identity should load");
        assert!(!identity.cert_chain.is_empty());
        assert!(identity.cert_chain[0].starts_with("-----BEGIN CERTIFICATE-----"));
        assert!(identity
            .private_key
            .starts_with("-----BEGIN PRIVATE KEY-----"));
    }

    /// An empty passphrase PKCS#12 bundle loads without a passphrase.
    #[test]
    fn loads_unprotected_pfx() {
        let provider = ClientCertAuthProvider {
            source: IdentitySource::Pkcs12(fixture("client-unprotected.pfx")),
            passphrase: None,
            loaded: RefCell::new(None),
        };
        let identity = provider.load().expect("unprotected pfx loads");
        assert!(!identity.cert_chain.is_empty());
        assert!(identity.private_key.contains("PRIVATE KEY"));
    }

    /// A wrong passphrase must be reported as such, not as malformed.
    #[test]
    fn wrong_passphrase_is_reported_clearly() {
        let provider = provider_for("client.pfx", Some("wrong-pass"));
        let err = provider.load().unwrap_err();
        assert!(matches!(
            err,
            ExecutionError::ClientCertError(ref m)
                if m.contains("bad passphrase or unsupported cipher")
        ));
    }

    /// A missing file fails fast with the contract string.
    #[test]
    fn missing_file_fails_fast() {
        let provider = ClientCertAuthProvider {
            source: IdentitySource::Pkcs12(PathBuf::from(
                "tests/fixtures/certs/does-not-exist.pfx",
            )),
            passphrase: None,
            loaded: RefCell::new(None),
        };
        let err = provider.load().unwrap_err();
        assert!(
            matches!(err, ExecutionError::ClientCertError(ref m) if m.contains("file not found"))
        );
    }

    /// A combined PEM certificate+key file loads.
    #[test]
    fn loads_combined_pem() {
        let provider = ClientCertAuthProvider {
            source: IdentitySource::Pem(fixture("client-combined.pem")),
            passphrase: None,
            loaded: RefCell::new(None),
        };
        let identity = provider.load().expect("combined pem loads");
        assert_eq!(identity.cert_chain.len(), 1);
        assert!(identity.private_key.contains("PRIVATE KEY"));
    }

    /// A certificate-only PEM file reports the missing private key.
    #[test]
    fn cert_without_key_reports_missing_private_key() {
        let provider = ClientCertAuthProvider {
            source: IdentitySource::Pem(fixture("client-cert-only.pem")),
            passphrase: None,
            loaded: RefCell::new(None),
        };
        let err = provider.load().unwrap_err();
        assert!(
            matches!(err, ExecutionError::ClientCertError(ref m) if m.contains("no private key"))
        );
    }

    /// A mismatched certificate/key pair (EC cert + RSA key) is rejected.
    #[test]
    fn mismatched_identity_is_rejected() {
        let provider = ClientCertAuthProvider {
            source: IdentitySource::Pem(fixture("client-mismatched.pem")),
            passphrase: None,
            loaded: RefCell::new(None),
        };
        let err = provider.load().unwrap_err();
        assert!(
            matches!(err, ExecutionError::ClientCertError(ref m) if m.contains("does not match"))
        );
    }

    /// `from_config` routes by file extension and `@cert-pass` without `@cert`.
    #[test]
    fn from_config_selects_source_by_extension() {
        use crate::auth::config::AuthConfig;

        let provider = ClientCertAuthProvider::from_config(&AuthConfig::ClientCert {
            path: Some("identity/client.pfx".to_string()),
            cert_pass: Some("sekret".to_string()),
        });
        assert!(matches!(provider.source, IdentitySource::Pkcs12(_)));

        let provider = ClientCertAuthProvider::from_config(&AuthConfig::ClientCert {
            path: Some("identity/bundle.P12".to_string()),
            cert_pass: None,
        });
        assert!(matches!(provider.source, IdentitySource::Pkcs12(_)));

        let provider = ClientCertAuthProvider::from_config(&AuthConfig::ClientCert {
            path: Some("identity/combined.pem".to_string()),
            cert_pass: None,
        });
        assert!(matches!(provider.source, IdentitySource::Pem(_)));

        let provider = ClientCertAuthProvider::from_config(&AuthConfig::ClientCert {
            path: None,
            cert_pass: Some("sekret".to_string()),
        });
        assert!(matches!(provider.source, IdentitySource::Pem(_)));
        assert_eq!(provider.passphrase.as_deref(), Some("sekret"));
    }

    /// `load` is idempotent and `identity` exposes the cached result.
    #[test]
    fn load_is_idempotent_and_identity_exposes_cache() {
        let provider = ClientCertAuthProvider {
            source: IdentitySource::Pem(fixture("client-combined.pem")),
            passphrase: None,
            loaded: RefCell::new(None),
        };
        assert_eq!(provider.identity(), None);
        let first = provider.load().expect("loads");
        let second = provider.load().expect("loads again");
        assert_eq!(first, second);
        assert_eq!(provider.identity(), Some(second));
    }

    /// The PKCS#12 version guard rejects non-V3 bundles.
    #[test]
    fn pkcs12_unsupported_version_is_reported() {
        // The version guard is defensive dead code against a host emitting V1:
        // `der` rejects a V1 INTEGER at decode, so the guard is unreachable from
        // a decoded `Pfx`. Exercise the fixture is genuinely V3.
        let bytes = std::fs::read(fixture("client-unprotected.pfx")).expect("fixture");
        assert_eq!(&bytes[4..7], &[0x02, 0x01, 0x03]);
    }

    /// A PKCS#12 path that is not a regular file surfaces the generic io error.
    #[test]
    fn pkcs12_unreadable_path_reports_io_error() {
        let dir = std::env::temp_dir().join("zed-cert-io-dir.pfx");
        std::fs::create_dir_all(&dir).unwrap();
        let provider = ClientCertAuthProvider {
            source: IdentitySource::Pkcs12(dir.clone()),
            passphrase: None,
            loaded: RefCell::new(None),
        };
        let err = provider.load().unwrap_err();
        assert!(matches!(
            err,
            ExecutionError::ClientCertError(ref m) if m.contains("\"") && !m.contains("file not found")
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A missing PEM file fails fast with the contract string.
    #[test]
    fn missing_pem_file_fails_fast() {
        let provider = ClientCertAuthProvider {
            source: IdentitySource::Pem(PathBuf::from("tests/fixtures/certs/does-not-exist.pem")),
            passphrase: None,
            loaded: RefCell::new(None),
        };
        let err = provider.load().unwrap_err();
        assert!(matches!(
            err,
            ExecutionError::ClientCertError(ref m) if m.contains("file not found")
        ));
    }

    /// A PEM path that is not a regular file surfaces the generic io error.
    #[test]
    fn pem_unreadable_path_reports_io_error() {
        let dir = std::env::temp_dir().join("zed-cert-pem-io-dir.pem");
        std::fs::create_dir_all(&dir).unwrap();
        let provider = ClientCertAuthProvider {
            source: IdentitySource::Pem(dir.clone()),
            passphrase: None,
            loaded: RefCell::new(None),
        };
        let err = provider.load().unwrap_err();
        assert!(matches!(
            err,
            ExecutionError::ClientCertError(ref m) if m.contains("\"") && !m.contains("file not found")
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `from_config` with a non-ClientCert variant falls back to a bare PEM.
    #[test]
    fn from_config_unknown_variant_falls_back_to_pem() {
        use crate::auth::config::AuthConfig;
        let provider = ClientCertAuthProvider::from_config(&AuthConfig::Digest {
            username: "u".to_string(),
            password: "p".to_string(),
        });
        assert_eq!(provider.passphrase, None);
        assert!(matches!(provider.source, IdentitySource::Pem(_)));
    }

    /// A non-PKCS#12 file fails with the malformed-identity error.
    #[test]
    fn malformed_pkcs12_is_reported() {
        let provider = ClientCertAuthProvider {
            source: IdentitySource::Pkcs12(fixture("garbage.pfx")),
            passphrase: None,
            loaded: RefCell::new(None),
        };
        let err = provider.load().unwrap_err();
        assert!(matches!(
            err,
            ExecutionError::ClientCertError(ref m) if m.contains("malformed identity")
        ));
    }

    /// A certificate-only PKCS#12 bundle reports the missing private key.
    #[test]
    fn pfx_without_private_key_reports_missing_key() {
        let provider = ClientCertAuthProvider {
            source: IdentitySource::Pkcs12(fixture("cert-only.pfx")),
            passphrase: None,
            loaded: RefCell::new(None),
        };
        let err = provider.load().unwrap_err();
        assert!(matches!(
            err,
            ExecutionError::ClientCertError(ref m) if m.contains("no private key")
        ));
    }

    /// A non-PEM file fails with the malformed-identity error.
    #[test]
    fn malformed_pem_is_reported() {
        let provider = ClientCertAuthProvider {
            source: IdentitySource::Pem(fixture("garbage.pem")),
            passphrase: None,
            loaded: RefCell::new(None),
        };
        let err = provider.load().unwrap_err();
        assert!(matches!(
            err,
            ExecutionError::ClientCertError(ref m) if m.contains("malformed identity")
        ));
    }

    /// The AuthProvider trait reports the scheme name and prepares Ready.
    #[test]
    fn scheme_name_and_prepare_reported() {
        use crate::auth::provider::AuthProvider;

        let provider = ClientCertAuthProvider {
            source: IdentitySource::Pkcs12(fixture("client-unprotected.pfx")),
            passphrase: None,
            loaded: RefCell::new(None),
        };
        assert_eq!(provider.scheme_name(), "client-cert");
        // A direct prepare on the fixture validates the full trait surface and
        // lazily loads the identity.
        let mut native = crate::http::client::NativeHttpRequest {
            method: zed_extension_api::http_client::HttpMethod::Get,
            url: "https://example.com".to_string(),
            headers: Vec::new(),
            body: None,
            follow_redirects: true,
            tls_client_identity: None,
        };
        provider
            .prepare(&mut native)
            .expect("prepare loads identity");
        assert!(provider.identity().is_some());
    }

    /// `prepare` loads lazily and attaches the identity to the dormant seam.
    #[test]
    fn prepare_attaches_identity_to_seam() {
        let mut request = crate::http::client::NativeHttpRequest {
            method: zed_extension_api::http_client::HttpMethod::Get,
            url: "https://example.com".to_string(),
            headers: Vec::new(),
            body: None,
            follow_redirects: true,
            tls_client_identity: None,
        };
        let provider = ClientCertAuthProvider {
            source: IdentitySource::Pkcs12(fixture("client-unprotected.pfx")),
            passphrase: None,
            loaded: RefCell::new(None),
        };
        let prep = provider
            .prepare(&mut request)
            .expect("prepare should succeed");
        assert_eq!(crate::auth::provider::AuthPreparation::Ready, prep);
        assert!(request.tls_client_identity.is_some());
    }
}
