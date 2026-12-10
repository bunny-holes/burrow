use aws_lc_rs::digest;
use burrow_domain::Fingerprint;
use rustls::CertificateError;
use rustls::pki_types::CertificateDer;
use webpki::EndEntityCert;

/// The SHA-256 of the certificate's public key, so a computer keeps its fingerprint when its certificate is made anew.
pub(crate) fn fingerprint_of(
    certificate: &CertificateDer<'_>,
) -> Result<Fingerprint, rustls::Error> {
    let certificate = EndEntityCert::try_from(certificate)
        .map_err(|_| rustls::Error::InvalidCertificate(CertificateError::BadEncoding))?;
    let digest = digest::digest(
        &digest::SHA256,
        certificate.subject_public_key_info().as_ref(),
    );
    let bytes = digest
        .as_ref()
        .try_into()
        .expect("SHA-256 is 32 bytes long");
    Ok(Fingerprint::from_sha256(bytes))
}
