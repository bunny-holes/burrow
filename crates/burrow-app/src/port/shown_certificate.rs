//! The certificate that Remote Desktop to this computer shows whoever connects. This computer tells it to a paired one
//! that connects next, which then knows this computer from any other that answers at its address.

use burrow_domain::CertificateDigest;

use super::Sink;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// What one `read` was shown. None when nothing took the connection or showed one.
    Read(Option<CertificateDigest>),
}

pub trait ShownCertificate: Send {
    /// Reads it by connecting as another computer would, so it is the one shown now. Returns at once; one `Read`
    /// follows. The system notes every connection, so it is read only when somebody is about to connect.
    fn read(&mut self, sink: Sink<Event>);
}
