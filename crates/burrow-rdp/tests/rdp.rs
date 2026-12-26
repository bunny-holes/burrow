//! The `RemoteScreen` contract on the real adapter, and what only Remote Desktop has.

mod remotefx;
mod windows;

use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::remote_screen::{
    End, Event, Host, Password, Picture, Pointer, RemoteScreen as _, ScreenInput, SignIn,
};
use burrow_app::port::shown_certificate::{self, ShownCertificate as _};
use burrow_domain::{KeyCode, Press, ScreenSize};
use burrow_rdp::{RdpCertificate, RdpScreen};
use burrow_testkit::contract::remote_screen::{self, Area, OtherComputer as _};
use ironrdp_server::DisplayUpdate;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::Runtime;
use windows::{Drawing, Identity, USER, Windows, nowhere};

const PATIENCE: Duration = Duration::from_secs(10);

fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| Runtime::new().expect("a runtime"))
}

fn screen() -> RdpScreen {
    RdpScreen::new(runtime().handle().clone())
}

macro_rules! contract {
    ($($name:ident)*) => {
        mod with_bitmaps {
            use super::*;
            $(
                #[test]
                #[ignore = "needs TCP sockets on loopback"]
                fn $name() {
                    remote_screen::$name(&mut screen(), &Windows::start(Drawing::Bitmaps));
                }
            )*
        }

        /// What Windows does with this adapter.
        mod with_the_graphics_pipeline {
            use super::*;
            $(
                #[test]
                #[ignore = "needs TCP sockets on loopback"]
                fn $name() {
                    remote_screen::$name(&mut screen(), &Windows::start(Drawing::Pipeline));
                }
            )*
        }
    };
}

contract! {
    the_screen_is_shown_after_signing_in
    a_change_leaves_the_other_tiles_as_they_were
    a_wrong_password_ends_it
    a_computer_with_another_certificate_ends_it
    what_is_put_in_arrives_in_order
    closing_ends_it_once
    opening_another_closes_the_first
    it_ends_when_the_user_signs_out_there
    another_size_is_shown
}

#[test]
fn closing_what_never_opened_does_nothing() {
    remote_screen::closing_what_never_opened_does_nothing(&mut screen());
}

#[test]
#[ignore = "needs TCP sockets on loopback"]
fn nobody_at_the_address_ends_it() {
    let there = Windows::start(Drawing::Bitmaps);
    remote_screen::nobody_at_the_address_ends_it(&mut screen(), &there, nowhere());
}

/// Windows sends most of what is no text in this one, a tile for every 64 by 64 pixels, and here several cores share them.
#[test]
#[ignore = "needs TCP sockets on loopback"]
fn what_comes_in_remotefx_is_where_it_belongs() {
    let there = Windows::start(Drawing::Pipeline);
    let mut screen = screen();
    let ears = signed_in(&mut screen, &there);
    let colour = |column: u16, row: u16| [40 + column as u8 * 20, 40 + row as u8 * 20, 0x80];

    there.draw_in_remotefx(&remotefx::frame(size(640, 480), colour));

    let picture = picture(&ears, |picture| {
        is_about(pixel(picture, 0, 479), colour(0, 7))
    });
    for (column, row) in (0..10).flat_map(|column| (0..8).map(move |row| (column, row))) {
        // The corners of the tile, the lowest of which are past the end of the screen.
        for (x, y) in [(0, 0), (63, 0), (0, 31), (63, 31)] {
            let found = pixel(&picture, column * 64 + x, row * 64 + y);
            assert!(
                is_about(found, colour(column, row)),
                "{found:?} in tile {column}, {row}"
            );
        }
    }
}

/// Windows sends what moves in this one to whoever can decode it, and so not to Linux, which may have no decoder.
#[test]
#[ignore = "needs TCP sockets on loopback"]
fn what_comes_in_h264_is_shown_and_nobody_is_sent_it_who_cannot() {
    // Orange on the left and blue on the right, as `h264` has it.
    let picture_in_h264 = [
        "000000016764000aac4c2223d370202014000003000400000300f23c4898460000000168e843010cb22c0000016588821d7f",
        "fee6c0f9963f0998041e0d3cb6f4348a6fd8934034fea83fe1d825720b7abb8a9efa74bc0bf2669581",
    ];
    let digits: Vec<u8> = picture_in_h264
        .concat()
        .bytes()
        .map(|digit| char::from(digit).to_digit(16).expect("a digit") as u8)
        .collect();
    let stream: Vec<u8> = digits
        .chunks(2)
        .map(|pair| pair[0] << 4 | pair[1])
        .collect();
    let there = Windows::start(Drawing::Pipeline);
    let mut screen = screen();
    let ears = signed_in(&mut screen, &there);
    let area = Area {
        left: 0,
        top: 0,
        width: 64,
        height: 48,
    };
    let has_decoder = cfg!(any(target_os = "macos", windows));
    assert_eq!(there.may_draw_in_h264(), has_decoder);
    if !has_decoder {
        return;
    }

    there.draw_in_h264(&stream, area);

    let (orange, blue) = ([0x00, 0x80, 0xff], [0xff, 0x40, 0x00]);
    let picture = picture(&ears, |picture| is_about(pixel(picture, 60, 40), blue));
    assert!(is_about(pixel(&picture, 3, 3), orange));
    assert!(is_about(pixel(&picture, 28, 44), orange));
    assert_eq!(pixel(&picture, 64, 48), [0, 0, 0, 0xff], "the rest stays");
}

fn picture(ears: &Receiver<Event>, is_it: impl Fn(&Picture) -> bool) -> Picture {
    loop {
        if let Event::Shows(picture) = ears.recv_timeout(PATIENCE).expect("a picture")
            && is_it(&picture)
        {
            return picture;
        }
    }
}

fn pixel(picture: &Picture, x: u16, y: u16) -> [u8; 4] {
    let tile = picture
        .tiles
        .iter()
        .find(|tile| {
            (tile.left..tile.left + tile.width).contains(&x)
                && (tile.top..tile.top + tile.height).contains(&y)
        })
        .expect("tiles cover the picture");
    let row = usize::from(y - tile.top) * usize::from(tile.width);
    let at = (row + usize::from(x - tile.left)) * 4;
    tile.pixels[at..at + 4].try_into().expect("a pixel")
}

/// Whether it is this colour but for what a codec loses.
fn is_about(found: [u8; 4], colour: [u8; 3]) -> bool {
    found
        .iter()
        .zip(colour)
        .all(|(found, wanted)| found.abs_diff(wanted) <= 6)
        && found[3] == 0xff
}

/// Older ones have nothing newer.
#[test]
#[ignore = "needs TCP sockets on loopback"]
fn a_computer_with_tls_1_2_alone_is_shown() {
    let there = Windows::start_with(Drawing::Bitmaps, &[&rustls::version::TLS12]);
    remote_screen::the_screen_is_shown_after_signing_in(&mut screen(), &there);
}

/// The number pad types digits, whatever the session there had before.
#[test]
#[ignore = "needs TCP sockets on loopback"]
fn a_session_starts_with_the_number_pad_on() {
    let there = Windows::start(Drawing::Bitmaps);
    let mut screen = screen();
    let _ears = signed_in(&mut screen, &there);

    assert_eq!(there.locks(), ["SynchronizeFlags(NUM_LOCK)"]);
}

/// Windows keeps the session when the window closes, and a key that stayed down would still be down in it.
#[test]
#[ignore = "needs TCP sockets on loopback"]
fn closing_lifts_what_is_down() {
    let there = Windows::start(Drawing::Bitmaps);
    let mut screen = screen();
    let _ears = signed_in(&mut screen, &there);
    let shift = |press| ScreenInput::Key {
        key: KeyCode::from_usage(0xe1).expect("a key"),
        press,
    };

    screen.put_in(shift(Press::Down));
    screen.close();

    assert_eq!(there.inputs(2), [shift(Press::Down), shift(Press::Up)]);
}

#[test]
#[ignore = "needs TCP sockets on loopback"]
fn the_pointer_is_the_one_there() {
    let there = Windows::start(Drawing::Bitmaps);
    let mut screen = screen();
    let ears = signed_in(&mut screen, &there);

    let (blue, orange) = ([0xff, 0x40, 0x00, 0xff], [0x00, 0x80, 0xff, 0xff]);
    // The lowest row comes first, as in a bitmap file.
    there.point_with(
        8,
        6,
        (3, 2),
        [[blue; 8].concat(), [orange; 8 * 5].concat()].concat(),
    );
    let shape = pointer(&ears, |pointer| match pointer {
        Pointer::Drawn(shape) => Some(shape),
        _ => None,
    });
    assert_eq!((shape.width, shape.height, shape.tip), (8, 6, (3, 2)));
    assert_eq!(
        shape.pixels,
        [[orange; 8 * 5].concat(), [blue; 8].concat()].concat()
    );

    there.update(DisplayUpdate::HidePointer);
    pointer(&ears, |pointer| (pointer == Pointer::Hidden).then_some(()));
    there.update(DisplayUpdate::DefaultPointer);
    pointer(&ears, |pointer| (pointer == Pointer::Arrow).then_some(()));
    // One from before, by its number alone.
    there.update(DisplayUpdate::CachedPointer(0));
    let again = pointer(&ears, |pointer| match pointer {
        Pointer::Drawn(shape) => Some(shape),
        _ => None,
    });
    assert_eq!(again, shape);
}

/// Somebody between the two computers, or another one at the address now. It gets as far as showing a certificate, and
/// by then has heard neither who wants to sign in nor anything of the password.
#[test]
#[ignore = "needs TCP sockets on loopback"]
fn an_impostor_is_told_nothing() {
    let there = Windows::start(Drawing::Bitmaps);
    let impostor = runtime()
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("a free port");
    let host = Host {
        address: impostor.local_addr().expect("its address"),
        ..there.host()
    };
    let heard = runtime().spawn(async move {
        let (stream, _) = impostor.accept().await.expect("somebody connects");
        let (request, stream) = asked_for_tls(stream).await;
        let secured = Identity::generate()
            .acceptor(rustls::DEFAULT_VERSIONS)
            .accept(stream)
            .await;
        (
            request,
            secured.map(|_| ()).map_err(|error| error.to_string()),
        )
    });
    let mut screen = screen();
    let (sink, ears) = ears();

    screen.open(host, there.sign_in(), size(640, 480), sink);

    let first = ears.recv_timeout(PATIENCE).expect("an end");
    assert_eq!(first, Event::Ended(End::AnotherComputer));
    let (request, secured) = runtime().block_on(heard).expect("the impostor's end");
    // In the clear it asks for network level authentication and names nobody.
    assert_eq!(request.len(), 19, "{request:?}");
    assert!(
        !request
            .windows(USER.len())
            .any(|part| part == USER.as_bytes())
    );
    let refusal = secured.expect_err("never past the certificate");
    assert!(refusal.contains("alert"), "{refusal}");
}

/// Certificates are no secret: anybody who was shown one can show it on. Only its owner can prove it.
#[test]
#[ignore = "needs TCP sockets on loopback"]
fn a_certificate_without_its_key_is_not_enough() {
    let genuine = Identity::generate();
    let impostor = runtime()
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("a free port");
    let host = Host {
        address: impostor.local_addr().expect("its address"),
        certificate: genuine.digest(),
    };
    let stolen = genuine.shown_by(&Identity::generate());
    runtime().spawn(async move {
        let (stream, _) = impostor.accept().await.expect("somebody connects");
        let (_, stream) = asked_for_tls(stream).await;
        let _ = stolen.accept(stream).await;
    });
    let mut screen = screen();
    let (sink, ears) = ears();
    let sign_in = SignIn {
        user: USER.to_owned(),
        password: Password::new("correct horse".to_owned()),
    };

    screen.open(host, sign_in, size(640, 480), sink);

    let first = ears.recv_timeout(PATIENCE).expect("an end");
    assert_eq!(first, Event::Ended(End::AnotherComputer));
}

/// Plays the start of a Remote Desktop: what it is asked first, and the answer that TLS comes next.
async fn asked_for_tls(mut stream: TcpStream) -> (Vec<u8>, TcpStream) {
    let mut request = vec![0; 4];
    stream
        .read_exact(&mut request)
        .await
        .expect("a first message");
    let length = usize::from(u16::from_be_bytes([request[2], request[3]]));
    request.resize(length, 0);
    stream
        .read_exact(&mut request[4..])
        .await
        .expect("all of the first message");
    // "Network level authentication", as Windows answers.
    stream
        .write_all(&[3, 0, 0, 19, 14, 0xd0, 0, 0, 0, 0, 0, 2, 0, 8, 0, 2, 0, 0, 0])
        .await
        .expect("an answer");
    (request, stream)
}

/// What a computer says of itself is what another finds there.
#[test]
#[ignore = "needs TCP sockets on loopback"]
fn the_certificate_is_the_one_whoever_connects_is_shown() {
    let there = Windows::start(Drawing::Bitmaps);

    assert_eq!(
        read_at(there.host().address),
        Some(there.host().certificate)
    );
    assert_eq!(read_at(nowhere()), None);
}

fn read_at(address: std::net::SocketAddr) -> Option<burrow_domain::CertificateDigest> {
    let (sender, read) = mpsc::channel();
    let sink = Sink::new(move |shown_certificate::Event::Read(certificate)| {
        sender.send(certificate).expect("the test waits");
    });
    RdpCertificate::at(address, runtime().handle().clone()).read(sink);
    read.recv_timeout(PATIENCE).expect("an answer")
}

/// A computer that goes away without a word, as when its cable is pulled and the system notices.
#[test]
#[ignore = "needs TCP sockets on loopback"]
fn it_ends_when_the_other_computer_is_gone() {
    let there = Windows::start(Drawing::Bitmaps);
    let mut screen = screen();
    let ears = signed_in(&mut screen, &there);

    drop(there);

    let end = loop {
        match ears.recv_timeout(PATIENCE).expect("an end") {
            Event::Ended(end) => break end,
            Event::SignedIn => panic!("it signed in before"),
            Event::Shows(_) | Event::Points(_) => {}
        }
    };
    assert_ne!(end, End::Closed);
}

fn signed_in(screen: &mut RdpScreen, there: &Windows) -> Receiver<Event> {
    let (sink, ears) = ears();
    screen.open(there.host(), there.sign_in(), size(640, 480), sink);
    let first = ears.recv_timeout(PATIENCE).expect("an answer");
    assert_eq!(first, Event::SignedIn);
    let corner = Area {
        left: 0,
        top: 0,
        width: 8,
        height: 8,
    };
    // Once something is shown, the other end is past its settings and takes input.
    there.paint(corner, [0xff; 3]);
    loop {
        if let Event::Shows(_) = ears.recv_timeout(PATIENCE).expect("a picture") {
            return ears;
        }
    }
}

fn pointer<T>(ears: &Receiver<Event>, pick: impl Fn(Pointer) -> Option<T>) -> T {
    loop {
        if let Event::Points(pointer) = ears.recv_timeout(PATIENCE).expect("a pointer")
            && let Some(found) = pick(pointer)
        {
            return found;
        }
    }
}

fn ears() -> (Sink<Event>, Receiver<Event>) {
    let (sender, ears) = mpsc::channel();
    let sink = Sink::new(move |event| {
        let _ = sender.send(event);
    });
    (sink, ears)
}

fn size(width: u32, height: u32) -> ScreenSize {
    ScreenSize::nearest(width, height, 100)
}
