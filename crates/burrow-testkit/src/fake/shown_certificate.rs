use burrow_app::port::Sink;
use burrow_app::port::shown_certificate::{Event, ShownCertificate};
use burrow_domain::CertificateDigest;

/// Remote Desktop to a computer that shows the certificate the test gave it, or none.
#[derive(Clone, Copy, Default)]
pub struct FakeShownCertificate {
    shown: Option<CertificateDigest>,
}

impl FakeShownCertificate {
    pub fn showing(certificate: CertificateDigest) -> Self {
        Self {
            shown: Some(certificate),
        }
    }
}

impl ShownCertificate for FakeShownCertificate {
    /// Answers on the calling thread.
    fn read(&mut self, sink: Sink<Event>) {
        sink.send(Event::Read(self.shown));
    }
}
