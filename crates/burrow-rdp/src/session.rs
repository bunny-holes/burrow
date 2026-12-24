//! A signed-in screen: what the other computer draws becomes pictures, and what the user does goes there.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::remote_screen::{End, Event, Pointer, PointerShape, ScreenInput};
use burrow_domain::ScreenSize;
use ironrdp_connector::connection_activation::{
    ConnectionActivationFactory, ConnectionActivationState,
};
use ironrdp_connector::{ConnectionResult, DesktopSize};
use ironrdp_core::WriteBuf;
use ironrdp_graphics::pointer::DecodedPointer;
use ironrdp_input::{Database, synchronize_event};
use ironrdp_pdu::rdp::server_error_info::{ErrorInfo, ProtocolIndependentCode};
use ironrdp_session::image::DecodedImage;
use ironrdp_session::{
    ActiveStage, ActiveStageBuilder, ActiveStageOutput, GracefulDisconnectReason, SessionResult,
};
use ironrdp_tokio::{FramedWrite as _, TokioFramed, single_sequence_step_read, split_tokio_framed};
use tokio::io::{ReadHalf, WriteHalf};
use tokio::net::TcpStream;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{Instant, sleep_until};
use tokio_rustls::client::TlsStream;

use crate::connect::Connected;
use crate::pace::Pace;
use crate::tiles::{FORMAT, Tiles};
use crate::{Command, failed, keys};

/// The least time between two pictures: no screen shows more than this many.
const BETWEEN_PICTURES: Duration = Duration::from_millis(8);

/// How long a window has to keep its size before the other computer is asked for it. It draws everything anew each time.
const KEEPS_ITS_SIZE: Duration = Duration::from_millis(200);

/// Shows the screen until it ends, which it always does with an `End`. The commands ending is the user closing it.
pub(crate) async fn show(
    connected: Connected,
    size: ScreenSize,
    wanted: ScreenSize,
    commands: &mut UnboundedReceiver<Command>,
    sink: &Sink<Event>,
) -> Result<Infallible, End> {
    let mut screen = Screen::new(connected, size, sink);
    // The window here may have changed while the other computer signed the user in.
    screen.wanted = Some((wanted, Instant::now()));
    screen.start_input().await?;
    loop {
        let picture_at = screen
            .tiles
            .has_changed()
            .then(|| screen.shown_at + BETWEEN_PICTURES);
        let resize_at = screen.resize_at();
        tokio::select! {
            biased;
            command = commands.recv() => {
                let Some(command) = command else {
                    screen.let_go().await;
                    return Err(End::Closed);
                };
                let waiting = std::iter::from_fn(|| commands.try_recv().ok());
                screen.obey(std::iter::once(command).chain(waiting)).await?;
            }
            () = until(picture_at) => screen.show(),
            () = until(resize_at) => screen.resize().await?,
            read = screen.reader.read_pdu() => {
                let (action, frame) = read.map_err(|error| failed("the connection broke", error))?;
                let received_at = screen.reader.last_read_at();
                let started = Instant::now();
                let done = screen
                    .stage
                    .process(&mut screen.image, action, &frame, received_at);
                screen.pace.decoded(started.elapsed());
                screen.take(done).await?;
            }
        }
    }
}

/// Never, when there is nothing to wait for.
async fn until(moment: Option<Instant>) {
    match moment {
        Some(moment) => sleep_until(moment).await,
        None => std::future::pending().await,
    }
}

struct Screen<'a> {
    stage: ActiveStage,
    reader: TokioFramed<ReadHalf<TlsStream<TcpStream>>>,
    writer: TokioFramed<WriteHalf<TlsStream<TcpStream>>>,
    image: DecodedImage,
    tiles: Tiles,
    shown_at: Instant,
    /// The size asked for last, and one still to be asked for with the moment to do it.
    size: ScreenSize,
    wanted: Option<(ScreenSize, Instant)>,
    /// Which keys and buttons are down there.
    held: Database,
    activations: ConnectionActivationFactory,
    sink: &'a Sink<Event>,
    pace: Pace,
}

impl<'a> Screen<'a> {
    fn new(connected: Connected, size: ScreenSize, sink: &'a Sink<Event>) -> Self {
        let Connected { framed, result } = connected;
        let ConnectionResult {
            io_channel_id,
            user_channel_id,
            message_channel_id,
            share_id,
            static_channels,
            desktop_size: DesktopSize { width, height },
            enable_server_pointer,
            pointer_software_rendering,
            activation_factory,
            compression_type,
            ..
        } = result;
        let (reader, writer) = split_tokio_framed(framed);
        Self {
            stage: ActiveStageBuilder {
                static_channels,
                user_channel_id,
                io_channel_id,
                message_channel_id,
                share_id,
                compression_type,
                enable_server_pointer,
                pointer_software_rendering,
            }
            .build(),
            reader,
            writer,
            image: DecodedImage::new(FORMAT, width, height),
            tiles: Tiles::new(width, height),
            shown_at: Instant::now(),
            size,
            wanted: None,
            held: Database::new(),
            activations: activation_factory,
            sink,
            pace: Pace::default(),
        }
    }

    /// Starts with nothing locked but the number pad, which types digits here. A session that was there before may have
    /// it otherwise.
    async fn start_input(&mut self) -> Result<(), End> {
        let done = self.stage.process_fastpath_input(
            &mut self.image,
            &[synchronize_event(false, true, false, false)],
        );
        self.take(done).await
    }

    /// Puts in what the user did, in order. The pointer skips the places it is not on any more.
    async fn obey(&mut self, commands: impl Iterator<Item = Command>) -> Result<(), End> {
        let mut inputs = Vec::new();
        for command in commands {
            match command {
                Command::PutIn(input) => {
                    if let (Some(ScreenInput::Point { .. }), ScreenInput::Point { .. }) =
                        (inputs.last(), input)
                    {
                        inputs.pop();
                    }
                    if !matches!(input, ScreenInput::Point { .. }) {
                        self.pace.asked(Instant::now());
                    }
                    inputs.push(input);
                }
                Command::Resize(size) => {
                    self.wanted = Some((size, Instant::now() + KEEPS_ITS_SIZE));
                }
            }
        }
        let events = self
            .held
            .apply(inputs.into_iter().flat_map(keys::operations));
        let done = self.stage.process_fastpath_input(&mut self.image, &events);
        self.take(done).await
    }

    /// Lifts what is down, so that no key stays down there after the window is gone. The connection is closed either way.
    async fn let_go(&mut self) {
        let events = self.held.release_all();
        let done = self.stage.process_fastpath_input(&mut self.image, &events);
        if let Err(end) = self.take(done).await {
            tracing::debug!(?end, "the screen ended before its keys were lifted");
        }
    }

    /// When to ask for another size, once the other computer can be asked.
    fn resize_at(&self) -> Option<Instant> {
        let (_, at) = self.wanted?;
        (self.stage.display_control_ready() == Some(true)).then_some(at)
    }

    async fn resize(&mut self) -> Result<(), End> {
        let Some((size, _)) = self.wanted.take().filter(|(size, _)| *size != self.size) else {
            return Ok(());
        };
        self.size = size;
        let asked = self.stage.encode_resize(
            size.width().into(),
            size.height().into(),
            Some(size.scale().into()),
            None,
        );
        match asked {
            Some(Ok(frame)) => self.write(&frame).await,
            Some(Err(error)) => {
                // It goes on at the size it has.
                tracing::warn!(error = %error.report(), ?size, "cannot ask for this size");
                Ok(())
            }
            None => Ok(()),
        }
    }

    fn show(&mut self) {
        let before = std::mem::replace(&mut self.shown_at, Instant::now());
        let picture = self.tiles.picture(&self.image);
        self.pace
            .shown(before, self.shown_at, self.shown_at.elapsed());
        self.sink.send(Event::Shows(picture));
    }

    /// Does what follows from something the engine did.
    async fn take(&mut self, done: SessionResult<Vec<ActiveStageOutput>>) -> Result<(), End> {
        let outputs = done.map_err(|error| failed("reading the screen", error.report()))?;
        if self.stage.take_graphics_output_reset().is_some() {
            self.tiles = Tiles::new(self.image.width(), self.image.height());
        }
        for area in self.stage.take_damage_regions() {
            self.tiles.changed(&area);
        }
        let mut pointer = None;
        for output in outputs {
            match output {
                ActiveStageOutput::ResponseFrame(frame) => self.write(&frame).await?,
                ActiveStageOutput::PointerDefault => pointer = Some(Pointer::Arrow),
                ActiveStageOutput::PointerHidden => pointer = Some(Pointer::Hidden),
                ActiveStageOutput::PointerBitmap(shape) => pointer = Some(drawn(&shape)),
                ActiveStageOutput::DeactivateAll => self.start_anew().await?,
                ActiveStageOutput::Terminate(reason) => {
                    return Err(ended(self.stage.take_server_error_info(), &reason));
                }
                ActiveStageOutput::ServerRedirection(_) => {
                    return Err(End::Failed(
                        "the other computer sends us to another one".to_owned(),
                    ));
                }
                // The damage says more exactly where it changed; the rest is nothing a window here shows.
                _ => {}
            }
        }
        if let Some(pointer) = pointer {
            self.sink.send(Event::Points(pointer));
        }
        Ok(())
    }

    /// The other computer stopped the screen to start it anew, as it does for another size: it says its settings again.
    async fn start_anew(&mut self) -> Result<(), End> {
        let mut activation = self.activations.create();
        let mut answer = WriteBuf::new();
        loop {
            let written = single_sequence_step_read(&mut self.reader, &mut activation, &mut answer)
                .await
                .map_err(|error| failed("starting the screen anew", error.report()))?;
            if written.size().is_some() {
                self.write(answer.filled()).await?;
            }
            match activation.connection_activation_state() {
                ConnectionActivationState::Finalized {
                    desktop_size: DesktopSize { width, height },
                    share_id,
                    static_channel_chunk_size,
                    enable_server_pointer,
                    pointer_software_rendering,
                    ..
                } => {
                    let is_understood = self.stage.reactivate(
                        activation.io_channel_id(),
                        activation.user_channel_id(),
                        share_id,
                        enable_server_pointer,
                        pointer_software_rendering,
                        static_channel_chunk_size,
                    );
                    if !is_understood {
                        return Err(End::Failed(
                            "the other computer said settings that make no sense".to_owned(),
                        ));
                    }
                    self.image = DecodedImage::new(FORMAT, width, height);
                    self.tiles = Tiles::new(width, height);
                    return Ok(());
                }
                ConnectionActivationState::Redirected { .. } => {
                    return Err(End::Failed(
                        "the other computer sends us to another one".to_owned(),
                    ));
                }
                _ => {}
            }
        }
    }

    async fn write(&mut self, frame: &[u8]) -> Result<(), End> {
        if frame.is_empty() {
            return Ok(());
        }
        self.writer
            .write_all(frame)
            .await
            .map_err(|error| failed("the connection broke", error))
    }
}

/// The pointer as the other computer drew it. The engine has red first.
fn drawn(shape: &DecodedPointer) -> Pointer {
    if shape.width == 0 || shape.height == 0 {
        return Pointer::Hidden;
    }
    let (pixels, _) = shape.bitmap_data.as_chunks::<4>();
    let pixels = pixels
        .iter()
        .flat_map(|&[red, green, blue, alpha]| [blue, green, red, alpha])
        .collect();
    Pointer::Drawn(Arc::new(PointerShape {
        width: shape.width,
        height: shape.height,
        tip: (shape.hotspot_x, shape.hotspot_y),
        pixels,
    }))
}

/// Why the other computer ended it. It gives a code just before, and only then is the reason more than that it did.
fn ended(code: Option<ErrorInfo>, reason: &GracefulDisconnectReason) -> End {
    use ProtocolIndependentCode as Code;
    match (code, reason) {
        (
            Some(ErrorInfo::ProtocolIndependentCode(
                Code::ServerDeniedConnection | Code::ServerInsufficientPrivileges,
            )),
            _,
        ) => End::NotAllowed,
        (
            Some(ErrorInfo::ProtocolIndependentCode(
                Code::DisconnectedByOtherconnection
                | Code::IdleTimeout
                | Code::LogoffByUser
                | Code::LogonTimeout
                | Code::RpcInitiatedDisconnect
                | Code::RpcInitiatedDisconnectByuser
                | Code::RpcInitiatedLogoff
                | Code::ServerReboot
                | Code::ServerShutdown
                | Code::SessionLocked,
            )),
            _,
        )
        | (
            None,
            GracefulDisconnectReason::UserInitiated | GracefulDisconnectReason::ServerInitiated,
        ) => End::EndedThere,
        (_, reason) => End::Failed(reason.description()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pointer_is_blue_first() {
        let shape = DecodedPointer {
            width: 2,
            height: 1,
            hotspot_x: 1,
            hotspot_y: 0,
            bitmap_data: vec![0xff, 0x80, 0x00, 0xff, 0xff, 0x80, 0x00, 0x80],
        };
        let Pointer::Drawn(drawn) = drawn(&shape) else {
            panic!("a pointer with pixels is drawn");
        };
        assert_eq!((drawn.width, drawn.height, drawn.tip), (2, 1, (1, 0)));
        assert_eq!(
            drawn.pixels,
            [0x00, 0x80, 0xff, 0xff, 0x00, 0x80, 0xff, 0x80]
        );
    }

    #[test]
    fn a_pointer_without_pixels_is_hidden() {
        let shape = DecodedPointer {
            width: 0,
            height: 0,
            hotspot_x: 0,
            hotspot_y: 0,
            bitmap_data: Vec::new(),
        };
        assert_eq!(drawn(&shape), Pointer::Hidden);
    }

    #[test]
    fn what_the_other_computer_says_last_tells_why() {
        let by_code = |code| {
            let reason = GracefulDisconnectReason::Other("a code".to_owned());
            ended(Some(ErrorInfo::from(code)), &reason)
        };
        // Signed out there, taken over by another connection, no right to come in.
        assert_eq!(by_code(0x0c), End::EndedThere);
        assert_eq!(by_code(0x05), End::EndedThere);
        assert_eq!(by_code(0x09), End::NotAllowed);
        assert_eq!(by_code(0x06), End::Failed("a code".to_owned()));
        assert_eq!(
            ended(None, &GracefulDisconnectReason::ServerInitiated),
            End::EndedThere
        );
    }
}
