//! What a window relies on from every `RemoteScreen`, against another computer that the test plays.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use burrow_app::port::remote_screen::{
    End, Event, Host, Password, Picture, RemoteScreen, ScreenInput, SignIn,
};
use burrow_domain::{Button, CertificateDigest, KeyCode, Press, ScreenSize};

use super::{ears, wait_for};

/// The other computer, as the test plays it.
pub trait OtherComputer {
    /// Where it is, and the certificate it shows.
    fn host(&self) -> Host;

    /// The account it takes.
    fn sign_in(&self) -> SignIn;

    /// Fills a part of its open screen with one colour, blue first.
    fn paint(&self, area: Area, colour: [u8; 3]);

    /// The user signs out there.
    fn sign_out(&self);

    /// What was put in there, once `count` inputs came.
    fn inputs(&self, count: usize) -> Vec<ScreenInput>;
}

/// A part of a screen.
#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub left: u16,
    pub top: u16,
    pub width: u16,
    pub height: u16,
}

const ORANGE: [u8; 3] = [0x00, 0x80, 0xff];
const BLUE: [u8; 3] = [0xff, 0x40, 0x00];

pub fn the_screen_is_shown_after_signing_in(
    screen: &mut dyn RemoteScreen,
    there: &dyn OtherComputer,
) {
    let (sink, ears) = ears();
    let size = size(640, 480);
    screen.open(there.host(), there.sign_in(), size, sink);

    let first = ears.recv_timeout(crate::PATIENCE).expect("an answer");
    assert_eq!(first, Event::SignedIn, "before anything is shown");
    there.paint(whole(640, 480), ORANGE);
    let picture = wait_for(&ears, "the screen in one colour", |event| match event {
        Event::Shows(picture) if is_all(&picture, ORANGE) => Some(picture),
        _ => None,
    });

    assert_eq!((picture.width, picture.height), (640, 480));
    assert_covered_once(&picture);
}

/// So that a small change on a large screen costs little to draw.
pub fn a_change_leaves_the_other_tiles_as_they_were(
    screen: &mut dyn RemoteScreen,
    there: &dyn OtherComputer,
) {
    let (ears, before) = shown(screen, there);
    let corner = Area {
        left: 600,
        top: 440,
        width: 40,
        height: 40,
    };

    there.paint(corner, BLUE);

    let after = wait_for(&ears, "the change", |event| match event {
        Event::Shows(picture) if pixel(&picture, 639, 479) == opaque(BLUE) => Some(picture),
        _ => None,
    });
    assert_eq!(pixel(&after, 599, 479), opaque(ORANGE));
    assert_eq!(pixel(&after, 600, 440), opaque(BLUE));
    let places = |picture: &Picture| -> Vec<_> {
        let place = |tile: &Arc<_>| {
            let tile: &burrow_app::port::remote_screen::Tile = tile;
            (tile.left, tile.top, tile.width, tile.height)
        };
        picture.tiles.iter().map(place).collect()
    };
    assert_eq!(places(&after), places(&before));
    for (before, after) in before.tiles.iter().zip(&*after.tiles) {
        let is_touched =
            after.left + after.width > corner.left && after.top + after.height > corner.top;
        assert_eq!(!Arc::ptr_eq(before, after), is_touched, "{after:?}");
    }
}

pub fn a_wrong_password_ends_it(screen: &mut dyn RemoteScreen, there: &dyn OtherComputer) {
    let (sink, ears) = ears();
    let sign_in = SignIn {
        password: Password::new("not this one".to_owned()),
        ..there.sign_in()
    };

    screen.open(there.host(), sign_in, size(640, 480), sink);

    assert_only_ends(&ears, &End::WrongSignIn);
}

pub fn a_computer_with_another_certificate_ends_it(
    screen: &mut dyn RemoteScreen,
    there: &dyn OtherComputer,
) {
    let (sink, ears) = ears();
    let host = Host {
        certificate: CertificateDigest::from_sha256([0x5a; 32]),
        ..there.host()
    };

    screen.open(host, there.sign_in(), size(640, 480), sink);

    assert_only_ends(&ears, &End::AnotherComputer);
}

/// `nowhere` is an address where nothing answers.
pub fn nobody_at_the_address_ends_it(
    screen: &mut dyn RemoteScreen,
    there: &dyn OtherComputer,
    nowhere: std::net::SocketAddr,
) {
    let (sink, ears) = ears();
    let host = Host {
        address: nowhere,
        ..there.host()
    };

    screen.open(host, there.sign_in(), size(640, 480), sink);

    assert_only_ends(&ears, &End::NoAnswer);
}

pub fn what_is_put_in_arrives_in_order(screen: &mut dyn RemoteScreen, there: &dyn OtherComputer) {
    let (_ears, _) = shown(screen, there);
    let key = |usage, press| ScreenInput::Key {
        key: KeyCode::from_usage(usage).expect("a key"),
        press,
    };
    let button = |button, press| ScreenInput::Button { button, press };
    let put_in = [
        ScreenInput::Point { x: 320, y: 240 },
        button(Button::Left, Press::Down),
        ScreenInput::Point { x: 321, y: 242 },
        button(Button::Left, Press::Up),
        // Shift and a, then the Windows key.
        key(0xe1, Press::Down),
        key(0x04, Press::Down),
        key(0x04, Press::Up),
        key(0xe1, Press::Up),
        key(0xe3, Press::Down),
        key(0xe3, Press::Up),
        ScreenInput::Wheel { dx: 0, dy: -120 },
        button(Button::Back, Press::Down),
        button(Button::Back, Press::Up),
    ];

    for input in put_in {
        screen.put_in(input);
    }

    assert_eq!(there.inputs(put_in.len()), put_in);
}

pub fn closing_ends_it_once(screen: &mut dyn RemoteScreen, there: &dyn OtherComputer) {
    let (ears, _) = shown(screen, there);

    screen.close();
    screen.close();
    screen.put_in(ScreenInput::Point { x: 1, y: 1 });
    screen.resize(size(800, 600));

    assert_eq!(ended(&ears), End::Closed);
    assert_silent(&ears);
}

pub fn closing_what_never_opened_does_nothing(screen: &mut dyn RemoteScreen) {
    screen.close();
}

pub fn opening_another_closes_the_first(screen: &mut dyn RemoteScreen, there: &dyn OtherComputer) {
    let (sink, ears) = ears();
    let both = |which: &'static str| {
        let sink = sink.clone();
        burrow_app::port::Sink::new(move |event| sink.send((which, event)))
    };
    screen.open(
        there.host(),
        there.sign_in(),
        size(640, 480),
        both("the first"),
    );
    wait_for(&ears, "the first", |heard| {
        (heard == ("the first", Event::SignedIn)).then_some(())
    });

    screen.open(
        there.host(),
        there.sign_in(),
        size(640, 480),
        both("the second"),
    );

    let end = wait_for(&ears, "the first's end", |(which, event)| {
        assert_eq!(which, "the first", "before the second says anything");
        match event {
            Event::Ended(end) => Some(end),
            _ => None,
        }
    });
    assert_eq!(end, End::Closed);
    wait_for(&ears, "the second", |(which, event)| {
        assert_eq!(which, "the second", "after the first has ended");
        (event == Event::SignedIn).then_some(())
    });
}

pub fn it_ends_when_the_user_signs_out_there(
    screen: &mut dyn RemoteScreen,
    there: &dyn OtherComputer,
) {
    let (ears, _) = shown(screen, there);

    there.sign_out();

    assert_eq!(ended(&ears), End::EndedThere);
    assert_silent(&ears);
}

pub fn another_size_is_shown(screen: &mut dyn RemoteScreen, there: &dyn OtherComputer) {
    let (ears, _) = shown(screen, there);

    screen.resize(size(700, 500));
    screen.resize(size(800, 600));

    let picture = wait_for(&ears, "the last size asked for", |event| match event {
        Event::Shows(picture) if (picture.width, picture.height) == (800, 600) => Some(picture),
        _ => None,
    });
    assert_covered_once(&picture);
    // It goes on as before at that size.
    there.paint(whole(800, 600), BLUE);
    wait_for(&ears, "the larger screen in one colour", |event| {
        matches!(event, Event::Shows(picture) if is_all(&picture, BLUE)).then_some(())
    });
}

/// Opens a screen of 640 × 480 and waits until it is orange.
fn shown(screen: &mut dyn RemoteScreen, there: &dyn OtherComputer) -> (Receiver<Event>, Picture) {
    let (sink, ears) = ears();
    screen.open(there.host(), there.sign_in(), size(640, 480), sink);
    wait_for(&ears, "signing in", |event| {
        (event == Event::SignedIn).then_some(())
    });
    there.paint(whole(640, 480), ORANGE);
    let picture = wait_for(&ears, "the screen in one colour", |event| match event {
        Event::Shows(picture) if is_all(&picture, ORANGE) => Some(picture),
        _ => None,
    });
    (ears, picture)
}

/// How it ended, once it did.
fn ended(ears: &Receiver<Event>) -> End {
    wait_for(ears, "the end", |event| match event {
        Event::Ended(end) => Some(end),
        _ => None,
    })
}

fn size(width: u32, height: u32) -> ScreenSize {
    ScreenSize::nearest(width, height, 100)
}

fn whole(width: u16, height: u16) -> Area {
    Area {
        left: 0,
        top: 0,
        width,
        height,
    }
}

fn opaque([blue, green, red]: [u8; 3]) -> [u8; 4] {
    [blue, green, red, 0xff]
}

fn pixel(picture: &Picture, x: u16, y: u16) -> [u8; 4] {
    let tile = picture
        .tiles
        .iter()
        .find(|tile| {
            (tile.left..tile.left + tile.width).contains(&x)
                && (tile.top..tile.top + tile.height).contains(&y)
        })
        .expect("a tile for every pixel");
    let at = usize::from(y - tile.top) * usize::from(tile.width) + usize::from(x - tile.left);
    tile.pixels.as_chunks().0[at]
}

fn is_all(picture: &Picture, colour: [u8; 3]) -> bool {
    let mut pixels = picture
        .tiles
        .iter()
        .flat_map(|tile| tile.pixels.as_chunks().0);
    pixels.all(|pixel| *pixel == opaque(colour))
}

fn assert_covered_once(picture: &Picture) {
    let mut covered = 0;
    for tile in &*picture.tiles {
        let pixels = usize::from(tile.width) * usize::from(tile.height);
        assert_eq!(tile.pixels.len(), pixels * 4, "{tile:?}");
        assert!(tile.left + tile.width <= picture.width, "{tile:?}");
        assert!(tile.top + tile.height <= picture.height, "{tile:?}");
        covered += pixels;
    }
    // Tiles inside the picture whose pixels add up to it, and `pixel` finding one for each corner.
    let all = usize::from(picture.width) * usize::from(picture.height);
    assert_eq!(covered, all);
    for x in [0, picture.width - 1] {
        for y in [0, picture.height - 1] {
            pixel(picture, x, y);
        }
    }
}

fn assert_only_ends(ears: &Receiver<Event>, expected: &End) {
    let first = ears
        .recv_timeout(crate::PATIENCE)
        .expect("an end within the time a test waits");
    assert_eq!(first, Event::Ended(expected.clone()));
    assert_silent(ears);
}

fn assert_silent(ears: &Receiver<Event>) {
    match ears.recv_timeout(Duration::from_millis(300)) {
        Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {}
        Ok(event) => panic!("{event:?} after the end"),
    }
}
