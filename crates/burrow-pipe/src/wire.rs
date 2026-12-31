//! What crosses the pipe, and how: a frame is the length of a message (four bytes, little-endian) and then the message,
//! in postcard. Both ends are the same program, so the shapes are the core's own types; a hello first makes sure both
//! ends are the same build, and a window of another build is refused rather than misread.

use std::io;

use burrow_app::{Msg, Snapshot};
use burrow_domain::{
    Cell, ComputerId, ComputerKey, Edge, InputPermission, Mark, NetworkId, Notice, PairingCode,
    PlaceId, PlaceName, WindowFocus,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Changes whenever what crosses the pipe changes its shape. 2: the snapshot says whether `AirDrop` slows a connection
/// (#100). 3: whoever is signed in may open the window, so only another build is refused (#131). 4: the window says what
/// the user does with keys, and asks for the pointer back (#146). 5: a connection says whether Remote Desktop to the other
/// computer is on, and the window can ask to turn it on (#133). 7: a connection says which certificate that Remote Desktop
/// shows, and the window can ask for it (#130). 8: the snapshot says where this computer is and what its places are, and
/// the window makes, joins, renames and deletes them (#135). 9: a notice says how many computers it is about (#157).
/// 10: the core has the window come forward (#72). 11: the snapshot says whether other computers can use the lock screen
/// (#128). 12: it says how the Tailscale on this computer is, and which computers are reached over it (#185).
/// 13: the automatic update preference and the switch that changes it (#195).
const PROTOCOL: u32 = 13;

/// The longest frame. A snapshot with a full shelf and a full desk is far below it.
const LONGEST: u32 = 4 * 1024 * 1024;

/// What each end says first: which build of Burrow it is.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct Hello {
    protocol: u32,
    version: String,
}

impl Hello {
    pub(crate) fn this_build() -> Self {
        Self {
            protocol: PROTOCOL,
            version: env!("CARGO_PKG_VERSION").to_owned(),
        }
    }
}

/// What the core's end says to a window.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) enum ToWindow {
    /// First, when the window is of the same build.
    Welcome(Hello),
    /// First, when it is not; then the core's end hangs up.
    OtherBuild,
    Snapshot(Box<Snapshot>),
    /// For the OS to show, as `Notifier::notify` asks.
    Notice(Notice),
    /// To the user, in front of what covers it, as `Presenter::bring_forward` asks.
    BringForward,
}

/// What a window says: first its hello, then what the user did. Nothing a port would say crosses here, so a program
/// that opens the pipe can do only what the window can.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) enum FromWindow {
    Hello(Hello),
    Focus(WindowFocus),
    OpenInputSettings(InputPermission),
    Ignore(ComputerId),
    Restore(ComputerId),
    Place {
        computer: ComputerId,
        cell: Cell,
    },
    Move {
        computer: ComputerId,
        cell: Cell,
    },
    Nudge {
        computer: ComputerId,
        toward: Edge,
    },
    UndoPlace(ComputerId),
    EndPairing(ComputerId),
    MakePlace {
        network: NetworkId,
        name: PlaceName,
        mark: Mark,
    },
    JoinPlace {
        network: NetworkId,
        place: PlaceId,
    },
    ForgetNetwork(NetworkId),
    RenamePlace {
        place: PlaceId,
        name: PlaceName,
        mark: Mark,
    },
    ForgetPlace(PlaceId),
    EnterPairingCode {
        computer: ComputerId,
        code: PairingCode,
        replacing: Option<ComputerId>,
    },
    DeclinePairing(ComputerId),
    CopyKey,
    KeyPasted(Option<ComputerKey>),
    TrustPastedKey,
    ForgetPastedKey,
    StartSharing,
    StopSharing,
    SetAutomaticUpdates(bool),
    TurnOnRemoteDesktop(ComputerId),
    OpenRemoteDesktop(ComputerId),
    BringPointerBack,
}

impl FromWindow {
    /// What the window says for `msg`, or `None` for what does not cross. Every message is named, so a new one does not
    /// compile until someone decides whether it crosses: one left out would be a control that does nothing (#146).
    pub(crate) fn from_msg(msg: Msg) -> Option<Self> {
        Some(match msg {
            Msg::WindowFocus(focus) => Self::Focus(focus),
            Msg::OpenInputSettings(permission) => Self::OpenInputSettings(permission),
            Msg::Ignore(computer) => Self::Ignore(computer),
            Msg::Restore(computer) => Self::Restore(computer),
            Msg::Place { computer, cell } => Self::Place { computer, cell },
            Msg::Move { computer, cell } => Self::Move { computer, cell },
            Msg::Nudge { computer, toward } => Self::Nudge { computer, toward },
            Msg::UndoPlace(computer) => Self::UndoPlace(computer),
            Msg::EndPairing(computer) => Self::EndPairing(computer),
            Msg::MakePlace { network, name, mark } => Self::MakePlace { network, name, mark },
            Msg::JoinPlace { network, place } => Self::JoinPlace { network, place },
            Msg::ForgetNetwork(network) => Self::ForgetNetwork(network),
            Msg::RenamePlace { place, name, mark } => Self::RenamePlace { place, name, mark },
            Msg::ForgetPlace(place) => Self::ForgetPlace(place),
            Msg::EnterPairingCode {
                computer,
                code,
                replacing,
            } => Self::EnterPairingCode {
                computer,
                code,
                replacing,
            },
            Msg::DeclinePairing(computer) => Self::DeclinePairing(computer),
            Msg::CopyKey => Self::CopyKey,
            Msg::KeyPasted(key) => Self::KeyPasted(key),
            Msg::TrustPastedKey => Self::TrustPastedKey,
            Msg::ForgetPastedKey => Self::ForgetPastedKey,
            Msg::SetAutomaticUpdates(enabled) => Self::SetAutomaticUpdates(enabled),
            Msg::StartSharing => Self::StartSharing,
            Msg::StopSharing => Self::StopSharing,
            Msg::TurnOnRemoteDesktop(computer) => Self::TurnOnRemoteDesktop(computer),
            Msg::OpenRemoteDesktop(computer) => Self::OpenRemoteDesktop(computer),
            Msg::BringPointerBack => Self::BringPointerBack,
            // It closes the window and leaves the core running for the computer's screen.
            Msg::Quit
            // Only a Mac asks for it, and there the window and the core are one process.
            | Msg::StartAgain
            | Msg::AutomaticUpdatesNotKept(_)
            | Msg::Update(_)
            | Msg::UpdateInstalled(_)
            // The core runs as SYSTEM, with none of the user's keys and hosts, so the desk does not offer it: a terminal
            // does it, which is the user's (#83).
            | Msg::PairOverSsh { .. }
            // Only a Mac has AirDrop, and there the window and the core are one process.
            | Msg::OpenAirDropSettings
            // What only a port, a terminal or the core's own loop says.
            | Msg::Started
            | Msg::NetworkLeft
            | Msg::NetworkSettled(_)
            | Msg::NetworkFailed(_)
            | Msg::TailscaleTold(_)
            | Msg::NearbyHeard(_)
            | Msg::NearbyGone(_)
            | Msg::DiscoveryFailed(_)
            | Msg::Listening(_)
            | Msg::ListeningFailed(_)
            | Msg::Connected { .. }
            | Msg::Unreachable { .. }
            | Msg::ConnectionClosed(_)
            | Msg::RoundTrip { .. }
            | Msg::CodeChecked { .. }
            | Msg::ClipboardReceived { .. }
            | Msg::Received { .. }
            | Msg::Crossed { .. }
            | Msg::Reached { .. }
            | Msg::Captured(_)
            | Msg::CaptureReleased
            | Msg::OwnInput
            | Msg::EntryRefused
            | Msg::ScreenChanged(_)
            | Msg::InputChecked(_)
            | Msg::AirDropChecked(_)
            | Msg::RemoteDesktopChecked(_)
            | Msg::RemoteDesktopTried(_)
            | Msg::RemoteDesktopShows(_)
            | Msg::WifiChecked { .. }
            | Msg::ProgressRead { .. }
            | Msg::Copied(_)
            | Msg::ClipboardFailed(_)
            | Msg::SshHosts(_)
            | Msg::RemoteKeyHeard { .. }
            | Msg::Introduced { .. }
            | Msg::Command { .. }
            | Msg::CommandsFailed(_)
            | Msg::PlacesRecalled(_)
            | Msg::PlacesNotKept(_)
            | Msg::Woke => return None,
        })
    }

    /// The message it is for the core. `None` for a hello, which only opens the conversation.
    pub(crate) fn into_msg(self) -> Option<Msg> {
        Some(match self {
            Self::Hello(_) => return None,
            Self::Focus(focus) => Msg::WindowFocus(focus),
            Self::OpenInputSettings(permission) => Msg::OpenInputSettings(permission),
            Self::Ignore(computer) => Msg::Ignore(computer),
            Self::Restore(computer) => Msg::Restore(computer),
            Self::Place { computer, cell } => Msg::Place { computer, cell },
            Self::Move { computer, cell } => Msg::Move { computer, cell },
            Self::Nudge { computer, toward } => Msg::Nudge { computer, toward },
            Self::UndoPlace(computer) => Msg::UndoPlace(computer),
            Self::EndPairing(computer) => Msg::EndPairing(computer),
            Self::MakePlace {
                network,
                name,
                mark,
            } => Msg::MakePlace {
                network,
                name,
                mark,
            },
            Self::JoinPlace { network, place } => Msg::JoinPlace { network, place },
            Self::ForgetNetwork(network) => Msg::ForgetNetwork(network),
            Self::RenamePlace { place, name, mark } => Msg::RenamePlace { place, name, mark },
            Self::ForgetPlace(place) => Msg::ForgetPlace(place),
            Self::EnterPairingCode {
                computer,
                code,
                replacing,
            } => Msg::EnterPairingCode {
                computer,
                code,
                replacing,
            },
            Self::DeclinePairing(computer) => Msg::DeclinePairing(computer),
            Self::CopyKey => Msg::CopyKey,
            Self::KeyPasted(key) => Msg::KeyPasted(key),
            Self::TrustPastedKey => Msg::TrustPastedKey,
            Self::ForgetPastedKey => Msg::ForgetPastedKey,
            Self::SetAutomaticUpdates(enabled) => Msg::SetAutomaticUpdates(enabled),
            Self::StartSharing => Msg::StartSharing,
            Self::StopSharing => Msg::StopSharing,
            Self::TurnOnRemoteDesktop(computer) => Msg::TurnOnRemoteDesktop(computer),
            Self::OpenRemoteDesktop(computer) => Msg::OpenRemoteDesktop(computer),
            Self::BringPointerBack => Msg::BringPointerBack,
        })
    }
}

/// Writes `message` as one frame.
pub(crate) async fn write<T: Serialize>(
    to: &mut (impl AsyncWrite + Unpin),
    message: &T,
) -> io::Result<()> {
    let bytes = postcard::to_stdvec(message).map_err(|error| invalid(&error))?;
    let length = u32::try_from(bytes.len())
        .ok()
        .filter(|length| *length <= LONGEST)
        .ok_or_else(|| invalid(&"a message longer than a frame may be"))?;
    to.write_all(&length.to_le_bytes()).await?;
    to.write_all(&bytes).await?;
    to.flush().await
}

/// Reads one frame. What the other end wrote is checked for its length before it is read, and for its shape after.
pub(crate) async fn read<T: DeserializeOwned>(
    from: &mut (impl AsyncRead + Unpin),
) -> io::Result<T> {
    let mut length = [0; 4];
    from.read_exact(&mut length).await?;
    let length = u32::from_le_bytes(length);
    if length > LONGEST {
        return Err(invalid(&"a frame longer than a frame may be"));
    }
    let mut bytes = vec![0; length as usize];
    from.read_exact(&mut bytes).await?;
    postcard::from_bytes(&bytes).map_err(|error| invalid(&error))
}

fn invalid(why: &dyn std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_string())
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use burrow_app::{SecureDesktop, State};
    use burrow_domain::{Computer, ComputerName, Fingerprint, Os};
    use tokio::io::{DuplexStream, duplex};

    use super::*;

    fn id(text: &str) -> ComputerId {
        ComputerId::from_claim(text).expect("a test id is letters and digits")
    }

    fn snapshot() -> Snapshot {
        let fingerprint = Fingerprint::from_sha256([7; 32]);
        let mut state = State::new(
            Computer {
                id: ComputerId::from_fingerprint(fingerprint),
                name: ComputerName::from_claim("desk-pc").expect("a name has letters"),
                os: Os::Windows,
            },
            fingerprint,
        );
        state.secure_desktop_is(SecureDesktop::Shut);
        state.snapshot()
    }

    fn what_the_window_says() -> Vec<Msg> {
        let cell = Cell::new(3, 1).expect("on the board");
        let network = NetworkId::from_hash([7; NetworkId::LENGTH]);
        let place = PlaceId::new(1);
        let name = PlaceName::from_typed("Home").expect("a name has letters");
        vec![
            Msg::WindowFocus(WindowFocus::Active),
            Msg::OpenInputSettings(InputPermission::Accessibility),
            Msg::Ignore(id("a")),
            Msg::Restore(id("a")),
            Msg::Place {
                computer: id("a"),
                cell,
            },
            Msg::Move {
                computer: id("a"),
                cell,
            },
            Msg::Nudge {
                computer: id("a"),
                toward: Edge::Left,
            },
            Msg::UndoPlace(id("a")),
            Msg::EndPairing(id("a")),
            Msg::MakePlace {
                network,
                name: name.clone(),
                mark: Mark::Ears,
            },
            Msg::JoinPlace { network, place },
            Msg::ForgetNetwork(network),
            Msg::RenamePlace {
                place,
                name,
                mark: Mark::Number(13),
            },
            Msg::ForgetPlace(place),
            Msg::EnterPairingCode {
                computer: id("a"),
                code: PairingCode::from_typed("012345").expect("six digits"),
                replacing: Some(id("b")),
            },
            Msg::DeclinePairing(id("a")),
            Msg::CopyKey,
            Msg::KeyPasted(Some(ComputerKey::of(
                &snapshot().this_computer,
                Fingerprint::from_sha256([7; 32]),
            ))),
            Msg::KeyPasted(None),
            Msg::TrustPastedKey,
            Msg::ForgetPastedKey,
            Msg::SetAutomaticUpdates(false),
            Msg::StartSharing,
            Msg::StopSharing,
            Msg::TurnOnRemoteDesktop(id("a")),
            Msg::OpenRemoteDesktop(id("a")),
            Msg::BringPointerBack,
        ]
    }

    #[test]
    fn what_the_window_says_reaches_the_core_as_it_was_said() {
        for msg in what_the_window_says() {
            let said = FromWindow::from_msg(msg.clone()).expect("the window says it");

            assert_eq!(said.into_msg(), Some(msg));
        }
    }

    #[test]
    fn quitting_and_what_ports_say_stay_out_of_the_pipe() {
        for msg in [
            Msg::Quit,
            Msg::Started,
            Msg::Woke,
            Msg::OwnInput,
            Msg::CaptureReleased,
            Msg::NearbyGone(id("a")),
        ] {
            assert_eq!(FromWindow::from_msg(msg.clone()), None, "{msg:?}");
        }
        assert_eq!(FromWindow::Hello(Hello::this_build()).into_msg(), None);
    }

    #[tokio::test]
    async fn a_snapshot_crosses_whole() {
        let (mut core, mut window) = duplex(64 * 1024);
        let sent = ToWindow::Snapshot(Box::new(snapshot()));

        write(&mut core, &sent).await.expect("the frame is written");
        let read: ToWindow = super::read(&mut window).await.expect("the frame is read");

        assert_eq!(read, sent);
    }

    /// A snapshot as it crosses, under the protocol it crosses in. A change of its shape changes these bytes, and then
    /// `PROTOCOL` changes with them: a window and a core of two builds of one version otherwise misread each other.
    #[test]
    fn a_snapshot_keeps_its_shape_under_its_protocol() {
        let bytes = postcard::to_stdvec(&ToWindow::Snapshot(Box::new(snapshot())))
            .expect("a snapshot is written");
        let hex = bytes.iter().fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").expect("a string takes text");
            hex
        });
        insta::assert_snapshot!(format!("protocol {PROTOCOL}\n{hex}"));
    }

    /// The hello of the build before this one: the same version, the protocol before.
    fn the_build_before() -> Hello {
        Hello {
            protocol: PROTOCOL - 1,
            ..Hello::this_build()
        }
    }

    /// One window opens the pipe, and then nobody.
    struct OneWindow(Option<DuplexStream>);

    impl crate::Listen for OneWindow {
        type Window = DuplexStream;

        async fn accept(&mut self) -> io::Result<DuplexStream> {
            match self.0.take() {
                Some(window) => Ok(window),
                None => std::future::pending().await,
            }
        }

        fn hang_up(&mut self, _window: DuplexStream) {}
    }

    #[tokio::test]
    async fn a_core_refuses_a_window_of_another_protocol() {
        let (mut window, core_side) = duplex(64 * 1024);
        let (outbox, _inbox) = burrow_app::mailbox();
        let _end = crate::serve(
            &tokio::runtime::Handle::current(),
            OneWindow(Some(core_side)),
            outbox,
        );

        write(&mut window, &FromWindow::Hello(the_build_before()))
            .await
            .expect("the hello is written");
        let answer: ToWindow = super::read(&mut window).await.expect("the core answers");

        assert_eq!(answer, ToWindow::OtherBuild);
    }

    #[tokio::test]
    async fn a_window_refuses_a_core_of_another_protocol() {
        let (mut window, mut core) = duplex(64 * 1024);
        let core_answers = async {
            let _hello: FromWindow = super::read(&mut core).await.expect("the window says hello");
            write(&mut core, &ToWindow::Welcome(the_build_before()))
                .await
                .expect("the welcome is written");
        };

        let (greeted, ()) = tokio::join!(crate::window_end::greet(&mut window), core_answers);

        assert_eq!(greeted, Err(crate::Error::OtherBuild));
    }

    #[tokio::test]
    async fn a_frame_longer_than_allowed_is_refused_before_it_is_read() {
        let (mut core, mut window) = duplex(64);
        core.write_all(&(LONGEST + 1).to_le_bytes())
            .await
            .expect("the length is written");

        let read = super::read::<ToWindow>(&mut window).await;

        assert_eq!(
            read.expect_err("too long").kind(),
            io::ErrorKind::InvalidData
        );
    }

    /// A `Place` of computer `a` in the cell at `column` and `row`, as postcard writes one: the variant's number, the
    /// id, the column, the row. A window made with `Cell` cannot write one off the board; another program can.
    async fn place_in(column: u8, row: u8) -> io::Result<FromWindow> {
        const PLACE: u32 = 5;
        let (mut window, mut core) = duplex(64);
        let bytes = postcard::to_stdvec(&(PLACE, "a", column, row)).expect("the bytes are made");
        let length = u32::try_from(bytes.len()).expect("short");
        window.write_all(&length.to_le_bytes()).await?;
        window.write_all(&bytes).await?;
        super::read(&mut core).await
    }

    #[tokio::test]
    async fn a_cell_off_the_board_is_not_read() {
        assert_eq!(
            place_in(3, 1).await.expect("a cell on the board"),
            FromWindow::Place {
                computer: id("a"),
                cell: Cell::new(3, 1).expect("on the board"),
            }
        );
        assert_eq!(
            place_in(9, 9).await.expect_err("off the board").kind(),
            io::ErrorKind::InvalidData
        );
    }
}
