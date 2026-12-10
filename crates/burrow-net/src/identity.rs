use std::fmt;

use burrow_domain::Fingerprint;
use rcgen::{CertificateParams, KeyPair};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};

use crate::fingerprint::fingerprint_of;

/// The name in the certificate. It is never trusted: a computer is known by its fingerprint.
const CERTIFICATE_NAME: &str = "burrow";

/// This computer's certificate and key. The key is kept between starts and the fingerprint is the key's, so a computer
/// is the same one at every start. The certificate is made anew on each start, which changes nothing a peer can tell.
pub struct Identity {
    pub(crate) certificate: CertificateDer<'static>,
    pub(crate) key: PrivatePkcs8KeyDer<'static>,
    pub(crate) fingerprint: Fingerprint,
}

impl Identity {
    /// A new key, and so a new fingerprint.
    pub fn generate() -> Result<Self, IdentityError> {
        Self::certified(&KeyPair::generate()?)
    }

    /// The identity of a key made by `generate` and kept (see `key`), with the fingerprint it always had.
    pub fn from_key(key: &[u8]) -> Result<Self, IdentityError> {
        Self::certified(&KeyPair::try_from(key)?)
    }

    /// The private key as PKCS#8 DER, for the store to keep. It must never reach a log.
    pub fn key(&self) -> &[u8] {
        self.key.secret_pkcs8_der()
    }

    fn certified(key_pair: &KeyPair) -> Result<Self, IdentityError> {
        let certificate = CertificateParams::new([CERTIFICATE_NAME.to_owned()])?
            .self_signed(key_pair)?
            .der()
            .clone();
        let fingerprint = fingerprint_of(&certificate)?;
        Ok(Self {
            certificate,
            key: PrivatePkcs8KeyDer::from(key_pair.serialize_der()),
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
    #[error("could not make this computer's key or certificate: {0}")]
    Certificate(#[from] rcgen::Error),
    #[error("could not read the public key of this computer's own certificate: {0}")]
    Unreadable(#[from] rustls::Error),
}

#[cfg(test)]
mod tests {
    use super::Identity;

    #[test]
    fn an_identity_made_again_from_its_key_has_the_same_fingerprint() {
        let first = Identity::generate().expect("an identity is made");

        let again = Identity::from_key(first.key()).expect("a key it made is read");

        assert_eq!(again.fingerprint(), first.fingerprint());
        assert_eq!(again.key(), first.key());
    }

    #[test]
    fn bytes_that_are_no_key_make_no_identity() {
        assert!(Identity::from_key(b"not a key").is_err());
        assert!(Identity::from_key(&[]).is_err());
    }
}
