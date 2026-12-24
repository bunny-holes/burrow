//! From an address to a signed-in connection: the first words in the clear, TLS to the one computer it may be, then the
//! name and password (network level authentication), then the settings of the screen.

use std::time::Duration;

use burrow_app::port::remote_screen::{End, Host, SignIn};
use burrow_domain::ScreenSize;
use ironrdp_connector::connection_activation::ConnectionActivationFactory;
use ironrdp_connector::sspi;
use ironrdp_connector::sspi::credssp::NStatusCode;
use ironrdp_connector::sspi::generator::NetworkRequest;
use ironrdp_connector::{
    AudioPlaybackMode, BitmapConfig, ClientConnector, Config, ConnectionOutcome, ConnectionResult,
    ConnectorError, ConnectorErrorExt as _, ConnectorErrorKind, ConnectorResult, Credentials,
    DesktopSize,
};
use ironrdp_displaycontrol::client::DisplayControlClient;
use ironrdp_dvc::DrdynvcClient;
use ironrdp_pdu::gcc::{ConnectionType, KeyboardType, RdpVersion};
use ironrdp_pdu::rdp::capability_sets::{
    MajorPlatformType, RailSupportLevel, client_codecs_capabilities,
};
use ironrdp_pdu::rdp::client_info::{PerformanceFlags, TimezoneInfo};
use ironrdp_tokio::{NetworkClient, TokioFramed};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::client::TlsStream;

use crate::tls::{self, Shown};
use crate::{failed, pipeline};

/// How long a computer has to take the connection. One on the desk answers in milliseconds.
const ANSWERS_WITHIN: Duration = Duration::from_secs(10);

/// How long everything after that may take, until its screen comes: signing in may start a session there.
const SIGNS_IN_WITHIN: Duration = Duration::from_secs(60);

/// What the other computer lists this one as.
const CLIENT_NAME: &str = "Burrow";

pub(crate) type Framed = TokioFramed<TlsStream<TcpStream>>;

/// A signed-in connection whose screen comes next.
pub(crate) struct Connected {
    pub(crate) framed: Framed,
    pub(crate) result: ConnectionResult,
}

/// Connects to `host` and signs in. Neither the name nor the password leaves before the other end has shown the
/// certificate of `host` and proved that it has its key.
pub(crate) async fn connect(
    host: Host,
    sign_in: SignIn,
    size: ScreenSize,
) -> Result<Connected, End> {
    let stream = timeout(ANSWERS_WITHIN, TcpStream::connect(host.address))
        .await
        .map_err(|_| End::NoAnswer)?
        .map_err(|error| {
            tracing::info!(address = %host.address, %error, "Remote Desktop does not answer");
            End::NoAnswer
        })?;
    // Keys and pointer moves are small, and each should go at once.
    stream
        .set_nodelay(true)
        .map_err(|error| failed("setting up the connection", error))?;
    timeout(SIGNS_IN_WITHIN, sign_in_over(stream, host, sign_in, size))
        .await
        .map_err(|_| End::Failed("signing in took too long".to_owned()))?
}

async fn sign_in_over(
    stream: TcpStream,
    host: Host,
    sign_in: SignIn,
    size: ScreenSize,
) -> Result<Connected, End> {
    let this_end = stream
        .local_addr()
        .map_err(|error| failed("setting up the connection", error))?;
    let mut connector = ClientConnector::new(config(size)?, this_end).with_static_channel(
        DrdynvcClient::new()
            .with_dynamic_channel(DisplayControlClient::new(|_| Ok(Vec::new())))
            .with_dynamic_channel(pipeline::client()),
    );

    let mut framed = TokioFramed::new(stream);
    let upgrade = ironrdp_tokio::connect_begin(&mut framed, &mut connector)
        .await
        .map_err(|error| failed("agreeing on the connection", error.report()))?;
    let tls = tls::connect(
        framed.into_inner_no_leftover(),
        host.address.ip(),
        Shown::Only(host.certificate),
    )
    .await
    .map_err(|error| {
        tracing::warn!(address = %host.address, %error, "no TLS with Remote Desktop");
        if tls::is_another(&error) {
            End::AnotherComputer
        } else {
            failed("securing the connection", error)
        }
    })?;
    let public_key = tls::public_key(&tls)
        .ok_or_else(|| End::Failed("its certificate has no key that can be read".to_owned()))?;

    // The first moment that somebody may be told who signs in: the other end is the computer the user chose.
    let (domain, user) = account(&sign_in.user);
    connector.config.domain = domain.map(str::to_owned);
    connector.config.credentials = Credentials::UsernamePassword {
        username: user.to_owned(),
        password: sign_in.password.reveal().to_owned(),
    };
    drop(sign_in);

    let mut framed = TokioFramed::new(tls);
    let upgraded = ironrdp_tokio::mark_as_upgraded(upgrade, &mut connector);
    let outcome = ironrdp_tokio::connect_finalize(
        upgraded,
        connector,
        &mut framed,
        &mut NoNetwork,
        host.address.ip().to_string().into(),
        public_key,
        None,
    )
    .await
    .map_err(|error| refused(&error))?;
    match outcome {
        ConnectionOutcome::Connected(mut result) => {
            // The engine keeps the settings for starting the screen anew, which takes no password any more.
            result.activation_factory = ConnectionActivationFactory::new(
                config(size)?,
                result.io_channel_id,
                result.user_channel_id,
            );
            Ok(Connected { framed, result })
        }
        // Another address with another certificate, which nobody the user chose has vouched for.
        ConnectionOutcome::Redirected(_) => Err(End::Failed(
            "the other computer sends us to another one".to_owned(),
        )),
    }
}

/// `DOMAIN\user` as its two parts. An address stays whole, as a Microsoft account has one for its name, and `.` is the
/// computer itself, which is where a name without a domain is looked for.
fn account(user: &str) -> (Option<&str>, &str) {
    match user.split_once('\\') {
        Some((domain, user)) => (Some(domain).filter(|&domain| domain != "."), user),
        None => (None, user),
    }
}

/// Why the other computer did not let us in.
fn refused(error: &ConnectorError) -> End {
    match error.kind() {
        ConnectorErrorKind::AccessDenied => End::NotAllowed,
        ConnectorErrorKind::Credssp(sspi::Error {
            nstatus: Some(status),
            ..
        }) => {
            tracing::info!(%status, "Remote Desktop refused the sign-in");
            match *status {
                NStatusCode::LOGON_FAILURE
                | NStatusCode::WRONG_PASSWORD
                | NStatusCode::NO_SUCH_USER
                | NStatusCode::INVALID_ACCOUNT_NAME => End::WrongSignIn,
                NStatusCode::ACCOUNT_RESTRICTION
                | NStatusCode::ACCOUNT_DISABLED
                | NStatusCode::ACCOUNT_LOCKED_OUT
                | NStatusCode::CTX_LOGON_DISABLED
                | NStatusCode::INVALID_LOGON_HOURS
                | NStatusCode::INVALID_WORKSTATION
                | NStatusCode::LOGON_NOT_GRANTED
                | NStatusCode::LOGON_TYPE_NOT_GRANTED
                | NStatusCode::PASSWORD_EXPIRED
                | NStatusCode::PASSWORD_MUST_CHANGE
                | NStatusCode::PASSWORD_RESTRICTION
                | NStatusCode::SMARTCARD_LOGON_REQUIRED => End::NotAllowed,
                status => failed("signing in", status),
            }
        }
        _ => failed("signing in", error.report()),
    }
}

/// What this end asks for and says of itself, before anybody signs in.
#[expect(
    deprecated,
    reason = "a field of the settings that the engine keeps beside its successor and has no default for"
)]
pub(crate) fn config(size: ScreenSize) -> Result<Config, End> {
    Ok(Config {
        desktop_size: DesktopSize {
            width: size.width(),
            height: size.height(),
        },
        desktop_scale_factor: size.scale().into(),
        monitor_layout: None,
        monitor_extended_layout: None,
        desktop_physical_size: None,
        desktop_orientation: None,
        device_scale_factor: None,
        relative_mouse_input: false,
        // Only with network level authentication: the other end proves who it is before it is told who signs in.
        enable_tls: false,
        enable_credssp: true,
        enable_standard_rdp_security: false,
        credentials: Credentials::UsernamePassword {
            username: String::new(),
            password: String::new(),
        },
        domain: None,
        client_build: 0,
        client_name: CLIENT_NAME.to_owned(),
        keyboard_type: KeyboardType::IBM_ENHANCED,
        keyboard_subtype: 0,
        keyboard_functional_keys_count: 12,
        // The layout the user has there.
        keyboard_layout: 0,
        connection_type: ConnectionType::Lan,
        ime_file_name: String::new(),
        bitmap: Some(BitmapConfig {
            lossy_compression: true,
            color_depth: 32,
            codecs: client_codecs_capabilities(&[])
                .map_err(|error| failed("choosing the codecs", error))?,
            drawing_orders: false,
        }),
        dig_product_id: String::new(),
        client_dir: String::new(),
        alternate_shell: String::new(),
        work_dir: String::new(),
        remote_application_mode: false,
        rail_support_level: RailSupportLevel::empty(),
        platform: if cfg!(windows) {
            MajorPlatformType::WINDOWS
        } else if cfg!(target_os = "macos") {
            MajorPlatformType::MACINTOSH
        } else {
            MajorPlatformType::UNIX
        },
        hardware_id: None,
        request_data: None,
        autologon: true,
        enable_audio_playback: false,
        enable_audio_capture: false,
        redirect_multiple_audio_devices: false,
        audio_playback_mode: Some(AudioPlaybackMode::Disabled),
        // What moves only to look nice is a whole picture for each step on its way here.
        performance_flags: PerformanceFlags::DISABLE_MENUANIMATIONS
            | PerformanceFlags::DISABLE_FULLWINDOWDRAG
            | PerformanceFlags::DISABLE_CURSOR_SHADOW
            | PerformanceFlags::ENABLE_FONT_SMOOTHING
            | PerformanceFlags::ENABLE_DESKTOP_COMPOSITION,
        license_cache: None,
        timezone_info: TimezoneInfo::default(),
        dynamic_time_zone: None,
        compression_type: None,
        enable_server_pointer: true,
        pointer_software_rendering: false,
        multitransport_flags: None,
        support_dyn_vc_gfx_protocol: true,
        rdp_version: RdpVersion::V10_12,
    })
}

/// Signing in with a name and a password asks no third computer.
struct NoNetwork;

impl NetworkClient for NoNetwork {
    fn send(
        &mut self,
        _request: &NetworkRequest,
    ) -> impl Future<Output = ConnectorResult<Vec<u8>>> {
        let refusal = ConnectorError::general("signing in asked for another computer");
        std::future::ready(Err(refusal))
    }
}

#[cfg(test)]
mod tests {
    use super::account;

    #[test]
    fn an_account_may_name_its_domain() {
        assert_eq!(account("ada"), (None, "ada"));
        assert_eq!(account("OFFICE\\ada"), (Some("OFFICE"), "ada"));
        assert_eq!(account(".\\ada"), (None, "ada"));
        assert_eq!(account("ada@example.com"), (None, "ada@example.com"));
        assert_eq!(
            account("MicrosoftAccount\\ada@example.com"),
            (Some("MicrosoftAccount"), "ada@example.com")
        );
    }
}
