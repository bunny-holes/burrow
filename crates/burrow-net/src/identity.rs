use std::fmt;

use burrow_domain::Fingerprint;
use rcgen::CertifiedKey;
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};

use crate::fingerprint::fingerprint_of;

/// The name in the certificate. It is never trusted: a computer is known by its fingerprint.
const CERTIFICATE_NAME: &str = "burrow";

/// This computer's certificate and key, made fresh on each start until the store keeps them.
pub struct Identity {
    pub(crate) certificate: CertificateDer<'static>,
    pub(crate) key: PrivatePkcs8KeyDer<'static>,
    pub(crate) fingerprint: Fingerprint,
}

impl Identity {
    pub fn generate() -> Result<Self, IdentityError> {
        let CertifiedKey { cert, signing_key } =
            rcgen::generate_simple_self_signed([CERTIFICATE_NAME.to_owned()])?;
        let certificate = cert.der().clone();
        let fingerprint = fingerprint_of(&certificate)?;
        Ok(Self {
            certificate,
            key: PrivatePkcs8KeyDer::from(signing_key.serialize_der()),
            fingerprint,
        })
    }

    pub fn fingerprint(&self) -> Fingerprint {
        self.fingerprint
    }
}

// By hand, so the key can never reach a log.
impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Identity")
            .field("fingerprint", &self.fingerprint)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum IdentityError {
    #[error("could not make this computer's certificate: {0}")]
    Certificate(#[from] rcgen::Error),
    #[error("could not read the public key of this computer's own certificate: {0}")]
    Unreadable(#[from] rustls::Error),
}
