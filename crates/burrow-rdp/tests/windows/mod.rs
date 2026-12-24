//! Another computer with Remote Desktop, played by `IronRDP`'s server on loopback: one screen, one account, and network
//! level authentication as Windows asks for it.

use std::net::{Ipv4Addr, SocketAddr};
use std::num::{NonZeroU16, NonZeroUsize};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc as channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use burrow_app::port::remote_screen::{Host, Password, ScreenInput, SignIn};
use burrow_domain::{Button, CertificateDigest, KeyCode, Press};
use burrow_testkit::contract::remote_screen::{Area, OtherComputer};
use ironrdp_displaycontrol::pdu::DisplayControlMonitorLayout;
use ironrdp_egfx::pdu::{Avc420Region, CapabilitiesAdvertisePdu, CapabilitySet};
use ironrdp_egfx::server::{GraphicsPipelineHandler, GraphicsPipelineServer};
use ironrdp_pdu::geometry::ExclusiveRectangle;
use ironrdp_pdu::rdp::capability_sets::BitmapCodecs;
use ironrdp_pdu::rdp::server_error_info::ProtocolIndependentCode;
use ironrdp_server::{
    BitmapUpdate, Credentials, DesktopSize, DisplayContext, DisplayUpdate, EgfxServerMessage,
    ErrorInfo, ErrorInfoDisconnectHandle, GfxContext, GfxDvcBridge, GfxServerFactory,
    GfxServerHandle, KeyboardEvent, MouseButton, MouseEvent, PixelFormat, RGBAPointer, RdpServer,
    RdpServerDisplay, RdpServerDisplayUpdates, RdpServerHandle, RdpServerInputHandler, ServerEvent,
    ServerEventSender, ServerResult,
};
use ironrdp_svc::ChannelFlags;
use rcgen::{CertificateParams, KeyPair};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::sign::{CertifiedKey, SingleCertAndKey};
use rustls::{ServerConfig, SupportedProtocolVersion};
use tokio::sync::mpsc;
use tokio::task::LocalSet;
use tokio_rustls::TlsAcceptor;
use x509_cert::Certificate;
use x509_cert::der::Decode as _;

const PATIENCE: Duration = Duration::from_secs(10);

pub(crate) const USER: &str = "ada";
const PASSWORD: &str = "correct horse";

/// How it sends what it draws.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Drawing {
    /// Bitmaps in the connection itself, as every Remote Desktop can.
    Bitmaps,
    /// The graphics pipeline, as Windows does for whoever takes it.
    Pipeline,
}

/// Certificate, key and what is known of them.
pub(crate) struct Identity {
    pub(crate) certificate: CertificateDer<'static>,
    key: PrivatePkcs8KeyDer<'static>,
}

impl Identity {
    pub(crate) fn generate() -> Self {
        let key = KeyPair::generate().expect("a key");
        let certificate = CertificateParams::new(vec!["there".to_owned()])
            .expect("a name")
            .self_signed(&key)
            .expect("a certificate");
        Self {
            certificate: certificate.der().clone(),
            key: PrivatePkcs8KeyDer::from(key.serialize_der()),
        }
    }

    pub(crate) fn digest(&self) -> CertificateDigest {
        let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, &self.certificate);
        CertificateDigest::from_sha256(digest.as_ref().try_into().expect("32 bytes"))
    }

    pub(crate) fn acceptor(&self, versions: &[&'static SupportedProtocolVersion]) -> TlsAcceptor {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(versions)
            .expect("versions the provider has")
            .with_no_client_auth()
            .with_single_cert(vec![self.certificate.clone()], self.key.clone_key().into())
            .expect("a certificate with its key");
        Arc::new(config).into()
    }

    /// This certificate, shown by somebody with a key of their own.
    pub(crate) fn shown_by(&self, thief: &Self) -> TlsAcceptor {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let key = provider
            .key_provider
            .load_private_key(thief.key.clone_key().into())
            .expect("a key it can use");
        let shown = CertifiedKey::new(vec![self.certificate.clone()], key);
        let config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("versions the provider has")
            .with_no_client_auth()
            .with_cert_resolver(Arc::new(SingleCertAndKey::from(shown)));
        Arc::new(config).into()
    }

    fn public_key(&self) -> Vec<u8> {
        let certificate = Certificate::from_der(&self.certificate).expect("a certificate");
        let key = certificate.tbs_certificate().subject_public_key_info();
        key.subject_public_key
            .as_bytes()
            .expect("whole bytes")
            .to_vec()
    }
}

pub(crate) struct Windows {
    host: Host,
    stage: Arc<Stage>,
    server: RdpServerHandle,
    ending: ErrorInfoDisconnectHandle,
    thread: Option<JoinHandle<()>>,
}

/// What the test and the server's own thread share.
struct Stage {
    drawing: Drawing,
    updates: mpsc::UnboundedSender<DisplayUpdate>,
    record: Mutex<Record>,
    changed: Condvar,
}

#[derive(Default)]
struct Record {
    inputs: Vec<ScreenInput>,
    /// Everything about the lock keys that was said.
    locks: Vec<String>,
    pipeline: Option<Pipeline>,
    events: Option<mpsc::UnboundedSender<ServerEvent>>,
}

struct Pipeline {
    server: GfxServerHandle,
    surface: Option<u16>,
}

impl Stage {
    fn lock(&self) -> MutexGuard<'_, Record> {
        self.record.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, change: impl FnOnce(&mut Record)) {
        change(&mut self.lock());
        self.changed.notify_all();
    }

    fn wait_until(&self, what: &str, ready: impl Fn(&Record) -> bool) -> MutexGuard<'_, Record> {
        let (record, timeout) = self
            .changed
            .wait_timeout_while(self.lock(), PATIENCE, |record| !ready(record))
            .unwrap_or_else(PoisonError::into_inner);
        assert!(!timeout.timed_out(), "{what} never happened");
        record
    }
}

impl Windows {
    pub(crate) fn start(drawing: Drawing) -> Self {
        Self::start_with(drawing, rustls::DEFAULT_VERSIONS)
    }

    pub(crate) fn start_with(
        drawing: Drawing,
        versions: &[&'static SupportedProtocolVersion],
    ) -> Self {
        let identity = Identity::generate();
        let certificate = identity.digest();
        let acceptor = identity.acceptor(versions);
        let public_key = identity.public_key();
        let (updates, drawn) = mpsc::unbounded_channel();
        let stage = Arc::new(Stage {
            drawing,
            updates,
            record: Mutex::default(),
            changed: Condvar::new(),
        });
        let (started, starts) = channel::channel();
        let there = Arc::clone(&stage);
        let thread = thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("a runtime");
            LocalSet::new().block_on(&runtime, async move {
                let factory: Option<Box<dyn GfxServerFactory>> = match drawing {
                    Drawing::Bitmaps => None,
                    Drawing::Pipeline => Some(Box::new(Pipelines(Arc::clone(&there)))),
                };
                let mut server = RdpServer::builder()
                    .with_addr((Ipv4Addr::LOCALHOST, 0))
                    .with_hybrid(acceptor, public_key)
                    .with_input_handler(Hands(Arc::clone(&there)))
                    .with_display_handler(Display {
                        stage: there,
                        size: DesktopSize {
                            width: 1024,
                            height: 768,
                        },
                        drawn: Arc::new(tokio::sync::Mutex::new(drawn)),
                    })
                    // Without the codecs that lose something, so that a colour arrives as it was painted.
                    .with_bitmap_codecs(BitmapCodecs(Vec::new()))
                    .with_gfx_factory(factory)
                    // As Windows does, whose screen takes the size of the one who connects.
                    .with_honor_client_desktop_size(Some(DesktopSize {
                        width: 8192,
                        height: 8192,
                    }))
                    .build();
                server.set_credentials(Some(Credentials {
                    username: USER.to_owned(),
                    password: PASSWORD.to_owned(),
                    domain: None,
                }));
                let handle = server.handle().clone();
                let ending = server.error_info_disconnect_handle();
                tokio::task::spawn_local(async move {
                    // It answers with nothing until it listens.
                    let address = loop {
                        if let Some(address) = handle.local_addr().await.expect("the server runs") {
                            break address;
                        }
                    };
                    started
                        .send((address, handle, ending))
                        .expect("the test waits");
                });
                server.run().await.expect("the server runs");
            });
        });
        let (address, server, ending) = starts.recv_timeout(PATIENCE).expect("the server starts");
        Self {
            host: Host {
                address,
                certificate,
            },
            stage,
            server,
            ending,
            thread: Some(thread),
        }
    }

    /// What the pointer looks like from now on, in the bytes Windows sends.
    pub(crate) fn point_with(&self, width: u16, height: u16, tip: (u16, u16), data: Vec<u8>) {
        self.update(DisplayUpdate::RGBAPointer(RGBAPointer {
            cache_index: 0,
            width,
            height,
            hot_x: tip.0,
            hot_y: tip.1,
            data,
        }));
    }

    pub(crate) fn update(&self, update: DisplayUpdate) {
        self.stage.updates.send(update).expect("the server runs");
    }

    /// What it was told of the lock keys, once it was told something.
    pub(crate) fn locks(&self) -> Vec<String> {
        self.stage
            .wait_until("the lock keys", |record| !record.locks.is_empty())
            .locks
            .clone()
    }
}

impl OtherComputer for Windows {
    fn host(&self) -> Host {
        self.host
    }

    fn sign_in(&self) -> SignIn {
        SignIn {
            user: USER.to_owned(),
            password: Password::new(PASSWORD.to_owned()),
        }
    }

    fn paint(&self, area: Area, colour: [u8; 3]) {
        match self.stage.drawing {
            Drawing::Bitmaps => self.update(DisplayUpdate::Bitmap(bitmap(area, colour))),
            Drawing::Pipeline => self.paint_through_the_pipeline(area, colour),
        }
    }

    fn sign_out(&self) {
        let code = ErrorInfo::ProtocolIndependentCode(ProtocolIndependentCode::LogoffByUser);
        assert!(self.ending.disconnect(code).is_ok(), "the server runs");
    }

    fn inputs(&self, count: usize) -> Vec<ScreenInput> {
        self.stage
            .wait_until("the input", |record| record.inputs.len() >= count)
            .inputs
            .clone()
    }
}

impl Windows {
    fn paint_through_the_pipeline(&self, area: Area, colour: [u8; 3]) {
        self.through_the_pipeline(|pipeline, events| pipeline.paint(area, colour, events));
    }

    /// Draws the whole screen in `RemoteFX` Progressive, whose stream `frame` is.
    pub(crate) fn draw_in_remotefx(&self, frame: &[u8]) {
        self.through_the_pipeline(|pipeline, events| {
            pipeline.draw(events, |server, surface| {
                server
                    .send_remotefx_progressive_frame(surface, 0, frame.to_vec(), 0)
                    .is_some()
            })
        });
    }

    /// Whether the one who connected said that it can decode H.264, once it has a picture.
    pub(crate) fn may_draw_in_h264(&self) -> bool {
        let record = self
            .stage
            .wait_until("the graphics pipeline", |record| record.pipeline.is_some());
        let pipeline = record.pipeline.as_ref().expect("waited for");
        let server = pipeline.server.lock().expect("no panic with it held");
        server.supports_avc420()
    }

    /// Draws the left upper corner in H.264, whose stream `picture` is, as large as `area` says.
    pub(crate) fn draw_in_h264(&self, picture: &[u8], area: Area) {
        let area = Avc420Region::full_frame(area.width, area.height, 10);
        self.through_the_pipeline(|pipeline, events| {
            pipeline.draw(events, |server, surface| {
                server
                    .send_avc420_frame(surface, picture, std::slice::from_ref(&area), 0)
                    .is_some()
            })
        });
    }

    /// Does `draw` once it can be done.
    fn through_the_pipeline(
        &self,
        draw: impl Fn(&mut Pipeline, &mpsc::UnboundedSender<ServerEvent>) -> bool,
    ) {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let mut record = self
                .stage
                .wait_until("the graphics pipeline", |record| record.pipeline.is_some());
            let events = record.events.clone().expect("given with the pipeline");
            let pipeline = record.pipeline.as_mut().expect("waited for");
            if draw(pipeline, &events) {
                return;
            }
            drop(record);
            assert!(Instant::now() < deadline, "the pipeline never got ready");
            thread::sleep(Duration::from_millis(1));
        }
    }
}

impl Pipeline {
    /// The surface that is the whole screen, once the other end has agreed on the pipeline.
    fn surface(&mut self, server: &mut GraphicsPipelineServer) -> Option<u16> {
        if !server.is_ready() {
            return None;
        }
        Some(*self.surface.get_or_insert_with(|| {
            let (width, height) = server.output_dimensions();
            let surface = server.create_surface(width, height).expect("a surface");
            assert!(server.map_surface_to_output(surface, 0, 0));
            surface
        }))
    }

    /// Draws with `send`. Whether it could: the other end has to have agreed on the pipeline first, and to have taken
    /// what was drawn before.
    fn draw(
        &mut self,
        events: &mpsc::UnboundedSender<ServerEvent>,
        send: impl FnOnce(&mut GraphicsPipelineServer, u16) -> bool,
    ) -> bool {
        let server = Arc::clone(&self.server);
        let mut server = server.lock().expect("no panic with it held");
        let is_sent = self
            .surface(&mut server)
            .is_some_and(|surface| send(&mut server, surface));
        if is_sent {
            Self::send(&mut server, events);
        }
        is_sent
    }

    fn paint(
        &mut self,
        area: Area,
        colour: [u8; 3],
        events: &mpsc::UnboundedSender<ServerEvent>,
    ) -> bool {
        let region = ExclusiveRectangle {
            left: area.left,
            top: area.top,
            right: area.left + area.width,
            bottom: area.top + area.height,
        };
        self.draw(events, |server, surface| {
            server
                .try_send_uncompressed_region(surface, &pixels(area, colour), region, 0)
                .is_ok()
        })
    }

    fn send(server: &mut GraphicsPipelineServer, events: &mpsc::UnboundedSender<ServerEvent>) {
        let channel = server.channel_id().expect("an open channel");
        let messages = ironrdp_dvc::encode_dvc_messages(
            channel,
            server.drain_output(),
            ChannelFlags::SHOW_PROTOCOL,
        )
        .expect("messages that fit");
        let event = ServerEvent::Egfx(EgfxServerMessage::SendMessages { messages });
        assert!(events.send(event).is_ok(), "the server runs");
    }
}

impl Drop for Windows {
    fn drop(&mut self) {
        let _ = self.server.shutdown("the test is over");
        if let Some(thread) = self.thread.take() {
            let ended = thread.join();
            if !thread::panicking() {
                ended.expect("the server ends well");
            }
        }
    }
}

struct Display {
    stage: Arc<Stage>,
    size: DesktopSize,
    drawn: Arc<tokio::sync::Mutex<mpsc::UnboundedReceiver<DisplayUpdate>>>,
}

#[async_trait::async_trait]
impl RdpServerDisplay for Display {
    async fn size(&mut self) -> DesktopSize {
        self.size
    }

    async fn request_initial_size(&mut self, client_size: DesktopSize) -> DesktopSize {
        self.size = client_size;
        self.size
    }

    async fn updates(
        &mut self,
        context: DisplayContext,
    ) -> ServerResult<Box<dyn RdpServerDisplayUpdates>> {
        if let Some(server) = context.gfx_handle {
            let DesktopSize { width, height } = self.size;
            server
                .lock()
                .expect("no panic with it held")
                .set_output_dimensions(width, height);
            self.stage.change(|record| {
                record.pipeline = Some(Pipeline {
                    server,
                    surface: None,
                });
            });
        }
        Ok(Box::new(Updates(Arc::clone(&self.drawn))))
    }

    fn request_layout(&mut self, layout: DisplayControlMonitorLayout) {
        let (width, height) = layout.desktop_size();
        let fits = |length: u32| u16::try_from(length).expect("a size that was asked for");
        self.size = DesktopSize {
            width: fits(width),
            height: fits(height),
        };
        let DesktopSize { width, height } = self.size;
        match self.stage.drawing {
            Drawing::Bitmaps => {
                let whole = Area {
                    left: 0,
                    top: 0,
                    width,
                    height,
                };
                for update in [
                    DisplayUpdate::Resize(self.size),
                    DisplayUpdate::Bitmap(bitmap(whole, [0; 3])),
                ] {
                    self.stage.updates.send(update).expect("the server runs");
                }
            }
            Drawing::Pipeline => self.stage.change(|record| {
                let events = record.events.clone().expect("given with the pipeline");
                let pipeline = record.pipeline.as_mut().expect("a screen that is shown");
                pipeline.surface = None;
                let whole = Area {
                    left: 0,
                    top: 0,
                    width,
                    height,
                };
                pipeline
                    .server
                    .lock()
                    .expect("no panic with it held")
                    .resize(width, height);
                assert!(pipeline.paint(whole, [0; 3], &events));
                self.stage
                    .updates
                    .send(DisplayUpdate::GraphicsResize(self.size))
                    .expect("the server runs");
            }),
        }
    }
}

struct Updates(Arc<tokio::sync::Mutex<mpsc::UnboundedReceiver<DisplayUpdate>>>);

#[async_trait::async_trait]
impl RdpServerDisplayUpdates for Updates {
    async fn next_update(&mut self) -> ServerResult<Option<DisplayUpdate>> {
        Ok(self.0.lock().await.recv().await)
    }
}

/// What is put in there, in the port's words.
struct Hands(Arc<Stage>);

impl Hands {
    fn note(&self, input: ScreenInput) {
        self.0.change(|record| record.inputs.push(input));
    }
}

impl RdpServerInputHandler for Hands {
    fn keyboard(&mut self, event: KeyboardEvent) {
        let (code, extended, press) = match event {
            KeyboardEvent::Pressed { code, extended, .. } => (code, extended, Press::Down),
            KeyboardEvent::Released { code, extended, .. } => (code, extended, Press::Up),
            KeyboardEvent::Synchronize(locks) => {
                self.0
                    .change(|record| record.locks.push(format!("{locks:?}")));
                return;
            }
            other => panic!("{other:?} was not put in"),
        };
        let usage = match (code, extended) {
            (0x1e, false) => 0x04,
            (0x2a, false) => 0xe1,
            (0x5b, true) => 0xe3,
            other => panic!("no test presses {other:?}"),
        };
        self.note(ScreenInput::Key {
            key: KeyCode::from_usage(usage).expect("a key"),
            press,
        });
    }

    fn mouse(&mut self, event: MouseEvent) {
        self.note(match event {
            MouseEvent::Move { x, y } => ScreenInput::Point { x, y },
            MouseEvent::Button {
                button, pressed, ..
            } => ScreenInput::Button {
                button: match button {
                    MouseButton::Left => Button::Left,
                    MouseButton::Right => Button::Right,
                    MouseButton::Middle => Button::Middle,
                    MouseButton::X1 => Button::Back,
                    MouseButton::X2 => Button::Forward,
                    other => panic!("no test presses {other:?}"),
                },
                press: if pressed { Press::Down } else { Press::Up },
            },
            MouseEvent::VerticalScroll { value } => ScreenInput::Wheel {
                dx: 0,
                dy: value.into(),
            },
            MouseEvent::HorizontalScroll { value } => ScreenInput::Wheel {
                dx: value.into(),
                dy: 0,
            },
            other => panic!("{other:?} was not put in"),
        });
    }
}

struct Pipelines(Arc<Stage>);

impl ServerEventSender for Pipelines {
    fn set_sender(&mut self, sender: mpsc::UnboundedSender<ServerEvent>) {
        self.0.change(|record| record.events = Some(sender));
    }
}

impl GfxServerFactory for Pipelines {
    fn build_gfx_handler(&self, _context: GfxContext) -> Box<dyn GraphicsPipelineHandler> {
        Box::new(Agreed)
    }

    fn build_server_with_handle(
        &self,
        _context: GfxContext,
    ) -> Option<(GfxDvcBridge, GfxServerHandle)> {
        let server = Arc::new(Mutex::new(GraphicsPipelineServer::new(Box::new(Agreed))));
        Some((GfxDvcBridge::new(Arc::clone(&server)), server))
    }
}

struct Agreed;

impl GraphicsPipelineHandler for Agreed {
    fn capabilities_advertise(&mut self, _advertised: &CapabilitiesAdvertisePdu) {}

    fn on_ready(&mut self, _negotiated: &CapabilitySet) {}
}

fn pixels(area: Area, [blue, green, red]: [u8; 3]) -> Vec<u8> {
    [blue, green, red, 0xff].repeat(usize::from(area.width) * usize::from(area.height))
}

fn bitmap(area: Area, colour: [u8; 3]) -> BitmapUpdate {
    BitmapUpdate {
        x: area.left,
        y: area.top,
        width: NonZeroU16::new(area.width).expect("some width"),
        height: NonZeroU16::new(area.height).expect("some height"),
        format: PixelFormat::BgrA32,
        data: pixels(area, colour).into(),
        stride: NonZeroUsize::new(usize::from(area.width) * 4).expect("some width"),
    }
}

/// An address where nothing answers: a port that was free a moment ago.
pub(crate) fn nowhere() -> SocketAddr {
    let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port");
    listener.local_addr().expect("its address")
}
