use std::sync::Arc;

use burrow_app::port::Sink;
use burrow_app::port::remote_screen::{
    End, Event, Host, Picture, RemoteScreen, ScreenInput, SignIn, Tile,
};
use burrow_domain::ScreenSize;

use super::Observed;
use crate::contract::remote_screen::{Area, OtherComputer};

struct Record {
    host: Host,
    sign_in: SignIn,
    open: Option<Open>,
    inputs: Vec<ScreenInput>,
}

struct Open {
    sink: Sink<Event>,
    picture: Picture,
}

/// The screen of a computer the test plays through a clone. It answers on the calling thread.
#[derive(Clone)]
pub struct FakeRemoteScreen {
    record: Arc<Observed<Record>>,
}

impl FakeRemoteScreen {
    /// The computer at `host`, which takes `sign_in` alone.
    pub fn of(host: Host, sign_in: SignIn) -> Self {
        Self {
            record: Observed::keeping(Record {
                host,
                sign_in,
                open: None,
                inputs: Vec::new(),
            }),
        }
    }

    pub fn is_open(&self) -> bool {
        self.record.lock().open.is_some()
    }

    /// The connection breaks, or the other computer ends it.
    pub fn end(&self, end: End) {
        if let Some(open) = self.record.change(|record| record.open.take()) {
            open.sink.send(Event::Ended(end));
        }
    }
}

impl RemoteScreen for FakeRemoteScreen {
    fn open(&mut self, host: Host, sign_in: SignIn, size: ScreenSize, sink: Sink<Event>) {
        self.close();
        let refusal = {
            let record = self.record.lock();
            if host.address != record.host.address {
                Some(End::NoAnswer)
            } else if host.certificate != record.host.certificate {
                Some(End::AnotherComputer)
            } else if sign_in != record.sign_in {
                Some(End::WrongSignIn)
            } else {
                None
            }
        };
        if let Some(end) = refusal {
            sink.send(Event::Ended(end));
            return;
        }
        let picture = black(size);
        self.record.change(|record| {
            record.open = Some(Open {
                sink: sink.clone(),
                picture: picture.clone(),
            });
        });
        sink.send(Event::SignedIn);
        sink.send(Event::Shows(picture));
    }

    fn put_in(&mut self, input: ScreenInput) {
        self.record.change(|record| {
            if record.open.is_some() {
                record.inputs.push(input);
            }
        });
    }

    fn resize(&mut self, size: ScreenSize) {
        self.draw(|_| black(size));
    }

    fn close(&mut self) {
        self.end(End::Closed);
    }
}

impl OtherComputer for FakeRemoteScreen {
    fn host(&self) -> Host {
        self.record.lock().host
    }

    fn sign_in(&self) -> SignIn {
        self.record.lock().sign_in.clone()
    }

    fn paint(&self, area: Area, colour: [u8; 3]) {
        self.draw(|picture| Picture {
            tiles: picture
                .tiles
                .iter()
                .map(|tile| painted(tile, area, colour))
                .collect(),
            ..*picture
        });
    }

    fn sign_out(&self) {
        self.end(End::EndedThere);
    }

    fn inputs(&self, count: usize) -> Vec<ScreenInput> {
        self.record
            .wait_until("the input", |record| record.inputs.len() >= count);
        self.record.lock().inputs.clone()
    }
}

impl FakeRemoteScreen {
    /// Shows what `draw` makes of the picture there is.
    fn draw(&self, draw: impl FnOnce(&Picture) -> Picture) {
        let shown = self.record.change(|record| {
            let open = record.open.as_mut()?;
            open.picture = draw(&open.picture);
            Some((open.sink.clone(), open.picture.clone()))
        });
        if let Some((sink, picture)) = shown {
            sink.send(Event::Shows(picture));
        }
    }
}

/// A screen before anything is drawn on it, in four tiles.
fn black(size: ScreenSize) -> Picture {
    let halves = |length: u16| [(0, length / 2), (length / 2, length - length / 2)];
    let tiles = halves(size.height())
        .into_iter()
        .flat_map(|(top, height)| {
            halves(size.width())
                .into_iter()
                .map(move |(left, width)| (left, top, width, height))
        })
        .map(|(left, top, width, height)| {
            let pixels = [0, 0, 0, 0xff].repeat(usize::from(width) * usize::from(height));
            Arc::new(Tile {
                left,
                top,
                width,
                height,
                pixels,
            })
        })
        .collect();
    Picture {
        width: size.width(),
        height: size.height(),
        tiles,
    }
}

/// `tile` with the part of `area` that is in it filled, or the same one when none is.
fn painted(tile: &Arc<Tile>, area: Area, [blue, green, red]: [u8; 3]) -> Arc<Tile> {
    let overlap = |start: u16, length: u16, from: u16, reach: u16| {
        let begins = from.clamp(start, start + length) - start;
        let ends = (from + reach).clamp(start, start + length) - start;
        usize::from(begins)..usize::from(ends)
    };
    let across = overlap(tile.left, tile.width, area.left, area.width);
    let down = overlap(tile.top, tile.height, area.top, area.height);
    if across.is_empty() || down.is_empty() {
        return Arc::clone(tile);
    }
    let mut pixels = tile.pixels.clone();
    for row in pixels
        .chunks_exact_mut(usize::from(tile.width) * 4)
        .take(down.end)
        .skip(down.start)
    {
        let (row, _) = row.as_chunks_mut();
        row[across.clone()].fill([blue, green, red, 0xff]);
    }
    Arc::new(Tile {
        left: tile.left,
        top: tile.top,
        width: tile.width,
        height: tile.height,
        pixels,
    })
}
