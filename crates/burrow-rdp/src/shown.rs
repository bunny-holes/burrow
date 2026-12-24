//! The certificate that a Remote Desktop shows, read by connecting to it as a screen would and leaving before anybody
//! signs in.

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::shown_certificate::{Event, ShownCertificate};
use burrow_domain::{CertificateDigest, ScreenSize};
use ironrdp_connector::ClientConnector;
use ironrdp_tokio::TokioFramed;
use tokio::net::TcpStream;
use tokio::runtime::Handle;
use tokio::time::timeout;

use crate::connect;
use crate::tls::{self, Shown};

/// Where this computer's own Remote Desktop listens.
const HERE: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 3389);

/// It answers from this very computer, but its service may only just have started.
const ANSWERS_WITHIN: Duration = Duration::from_secs(5);

/// The certificate of the Remote Desktop to this computer.
pub struct RdpCertificate {
    runtime: Handle,
    address: SocketAddr,
}

impl RdpCertificate {
    pub fn new(runtime: Handle) -> Self {
        Self::at(HERE, runtime)
    }

    /// Of the Remote Desktop at another address, for the tests.
    pub fn at(address: SocketAddr, runtime: Handle) -> Self {
        Self { runtime, address }
    }
}

impl ShownCertificate for RdpCertificate {
    fn read(&mut self, sink: Sink<Event>) {
        let address = self.address;
        self.runtime.spawn(async move {
            let read = match timeout(ANSWERS_WITHIN, read(address)).await {
                Ok(Ok(certificate)) => certificate,
                Ok(Err(why)) => {
                    tracing::warn!(%address, why, "Remote Desktop did not get to its certificate");
                    None
                }
                Err(_) => {
                    tracing::warn!(%address, "Remote Desktop does not answer");
                    None
                }
            };
            sink.send(Event::Read(read));
        });
    }
}

async fn read(address: SocketAddr) -> Result<Option<CertificateDigest>, String> {
    let stream = TcpStream::connect(address)
        .await
        .map_err(|error| error.to_string())?;
    let this_end = stream.local_addr().map_err(|error| error.to_string())?;
    // The size of a screen that is never opened.
    let settings =
        connect::config(ScreenSize::nearest(0, 0, 100)).map_err(|end| format!("{end:?}"))?;
    let mut framed = TokioFramed::new(stream);
    ironrdp_tokio::connect_begin(&mut framed, &mut ClientConnector::new(settings, this_end))
        .await
        .map_err(|error| error.report().to_string())?;
    let tls = tls::connect(framed.into_inner_no_leftover(), address.ip(), Shown::Any)
        .await
        .map_err(|error| error.to_string())?;
    Ok(tls::certificate(&tls))
}
