//! TLS to a Remote Desktop. Its certificate is one it made itself, so nothing is asked of who signed it, what it names or
//! when it ends: only which one it is. The signature is always checked, which proves the other end holds the key.

use std::io;
use std::net::IpAddr;
use std::sync::Arc;

use aws_lc_rs::digest::{SHA256, digest};
use burrow_domain::CertificateDigest;
use rustls::client::Resumption;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::WebPkiSupportedAlgorithms;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, ClientConfig, DigitallySignedStruct, SignatureScheme};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;
use x509_cert::Certificate;
use x509_cert::der::Decode as _;

/// Which certificate the other end may show.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Shown {
    /// That of one computer.
    Only(CertificateDigest),
    /// Any, to read which it is.
    Any,
}

pub(crate) async fn connect(
    stream: TcpStream,
    there: IpAddr,
    shown: Shown,
) -> io::Result<TlsStream<TcpStream>> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let verifier = Verifier {
        shown,
        algorithms: provider.signature_verification_algorithms,
    };
    let mut config = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
        .map_err(io::Error::other)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    // Every connection shows the certificate anew.
    config.resumption = Resumption::disabled();
    TlsConnector::from(Arc::new(config))
        .connect(ServerName::from(there), stream)
        .await
}

/// Whether `connect` failed because of who is at the other end: it shows another certificate, or has not its key.
pub(crate) fn is_another(error: &io::Error) -> bool {
    error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<rustls::Error>())
        .is_some_and(|inner| matches!(inner, rustls::Error::InvalidCertificate(_)))
}

pub(crate) fn certificate(tls: &TlsStream<TcpStream>) -> Option<CertificateDigest> {
    leaf(tls).map(digest_of)
}

/// The key of the certificate, which signing in over this connection is bound to.
pub(crate) fn public_key(tls: &TlsStream<TcpStream>) -> Option<Vec<u8>> {
    let certificate = Certificate::from_der(leaf(tls)?).ok()?;
    let key = certificate.tbs_certificate().subject_public_key_info();
    key.subject_public_key.as_bytes().map(<[u8]>::to_vec)
}

fn leaf(tls: &TlsStream<TcpStream>) -> Option<&CertificateDer<'static>> {
    tls.get_ref().1.peer_certificates()?.first()
}

fn digest_of(certificate: &CertificateDer<'_>) -> CertificateDigest {
    let mut bytes = [0; 32];
    bytes.copy_from_slice(digest(&SHA256, certificate).as_ref());
    CertificateDigest::from_sha256(bytes)
}

#[derive(Debug)]
struct Verifier {
    shown: Shown,
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for Verifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        match self.shown {
            Shown::Only(certificate) if certificate != digest_of(end_entity) => {
                Err(CertificateError::ApplicationVerificationFailure.into())
            }
            Shown::Only(_) | Shown::Any => Ok(ServerCertVerified::assertion()),
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}
