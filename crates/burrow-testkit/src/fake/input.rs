//! Fakes for the mouse and keyboard ports. A clone the test keeps sees what the core did to the other, and the test
//! plays the OS: it crosses edges, types and takes the pointer back.

use std::sync::Arc;

use burrow_app::port::Sink;
use burrow_app::port::input_capture::{self, InputCapture};
use burrow_app::port::input_emulation::{self, InputEmulation};
use burrow_domain::{Along, Edge, Input, InputPermission, InputStatus};

use super::Observed;

#[derive(Default)]
struct CaptureRecord {
    sink: Option<Sink<input_capture::Event>>,
    refusal: Option<input_capture::Error>,
    permissions: Option<InputStatus>,
    screen: input_capture::Screen,
    opened: Vec<InputPermission>,
    starts: usize,
    stops: usize,
    watched: Vec<Edge>,
    releases: usize,
    released_to: Vec<(Edge, Along)>,
    watching_own_input: bool,
    keeps: usize,
}

/// An `InputCapture` the test drives: `cross`, `reach`, `input`, `release_keys_pressed` and `use_own_input` are what
/// the OS would tell.
#[derive(Clone)]
pub struct FakeInputCapture {
    kept: Arc<Observed<CaptureRecord>>,
}

impl FakeInputCapture {
    pub fn new() -> Self {
        Self {
            kept: Observed::new(),
        }
    }

    /// Starting fails with `error`, as when the OS asks the user for a permission first.
    #[must_use]
    pub fn refusing(self, error: input_capture::Error) -> Self {
        self.kept.change(|record| record.refusal = Some(error));
        self
    }

    /// The pointer crosses the middle of `edge`: capture begins.
    pub fn cross(&self, edge: Edge) {
        self.cross_at(edge, Along::MIDDLE);
    }

    /// The pointer crosses `edge`, there `along` it: capture begins.
    pub fn cross_at(&self, edge: Edge, along: Along) {
        self.tell(input_capture::Event::Crossed { edge, along });
    }

    /// The pointer another computer's input moves reaches the middle of `edge`: nothing is captured.
    pub fn reach(&self, edge: Edge) {
        self.reach_at(edge, Along::MIDDLE);
    }

    /// The pointer another computer's input moves reaches `edge`, there `along` it: nothing is captured.
    pub fn reach_at(&self, edge: Edge, along: Along) {
        self.tell(input_capture::Event::Reached { edge, along });
    }

    /// The user does `input` while captured.
    pub fn input(&self, input: Input) {
        self.tell(input_capture::Event::Input(input));
    }

    /// The user takes the pointer and keyboard back with the release keys.
    pub fn release_keys_pressed(&self) {
        self.tell(input_capture::Event::Released);
    }

    pub fn set_screen(&self, screen: input_capture::Screen) {
        self.kept.change(|record| record.screen = screen);
        self.tell(input_capture::Event::ScreenChanged(screen));
    }

    pub fn set_permissions(&self, status: InputStatus) {
        self.kept.change(|record| record.permissions = Some(status));
        if !status.controllable() {
            self.tell(input_capture::Event::AccessLost(status));
        }
    }

    /// Someone uses this computer's own mouse or keyboard. Told only while watched for, and once, as by the real one.
    pub fn use_own_input(&self) {
        let watched = self
            .kept
            .change(|record| std::mem::replace(&mut record.watching_own_input, false));
        if watched {
            self.tell(input_capture::Event::OwnInput);
        }
    }

    /// Whether this computer's own mouse and keyboard are watched for now.
    pub fn watching_own_input(&self) -> bool {
        self.kept.lock().watching_own_input
    }

    pub fn wait_for_watching_own_input(&self, watching: bool) {
        self.kept
            .wait_until("this computer's own input being watched for", |record| {
                record.watching_own_input == watching
            });
    }

    /// How many times it was started.
    pub fn starts(&self) -> usize {
        self.kept.lock().starts
    }

    /// How many times a started capture was stopped.
    pub fn stops(&self) -> usize {
        self.kept.lock().stops
    }

    /// The edges last watched.
    pub fn watched(&self) -> Vec<Edge> {
        self.kept.lock().watched.clone()
    }

    /// How many times the core gave the pointer and keyboard back, wherever the cursor went.
    pub fn releases(&self) -> usize {
        self.kept.lock().releases
    }

    /// Where the core gave the cursor back when it said where, in order.
    pub fn released_to(&self) -> Vec<(Edge, Along)> {
        self.kept.lock().released_to.clone()
    }

    /// How many times the core kept the capture.
    pub fn keeps(&self) -> usize {
        self.kept.lock().keeps
    }

    pub fn wait_for_keeps(&self, keeps: usize) {
        self.kept
            .wait_until("the core keeping the capture", |record| {
                record.keeps >= keeps
            });
    }

    pub fn wait_for_starts(&self, starts: usize) {
        self.kept
            .wait_until("the capture starting", |record| record.starts >= starts);
    }

    pub fn wait_for_stops(&self, stops: usize) {
        self.kept
            .wait_until("the capture stopping", |record| record.stops >= stops);
    }

    /// Waits until exactly `edges` are watched.
    pub fn wait_for_watched(&self, edges: &[Edge]) {
        self.kept
            .wait_until("the edges being watched", |record| record.watched == edges);
    }

    pub fn wait_for_releases(&self, releases: usize) {
        self.kept
            .wait_until("the pointer being given back", |record| {
                record.releases >= releases
            });
    }

    /// What happens while not started goes nowhere, as with the real one.
    fn tell(&self, event: input_capture::Event) {
        if let Some(sink) = self.kept.lock().sink.clone() {
            sink.send(event);
        }
    }
}

impl Default for FakeInputCapture {
    fn default() -> Self {
        Self::new()
    }
}

impl InputCapture for FakeInputCapture {
    fn permissions(&self) -> InputStatus {
        self.kept.lock().permissions.unwrap_or(InputStatus::Allowed)
    }

    fn open_settings(&self, permission: InputPermission) {
        self.kept.change(|record| record.opened.push(permission));
    }

    fn start(
        &mut self,
        sink: Sink<input_capture::Event>,
    ) -> Result<input_capture::Screen, input_capture::Error> {
        if let Some(error) = self.kept.lock().refusal.clone() {
            return Err(error);
        }
        self.stop();
        self.kept.change(|record| {
            record.sink = Some(sink);
            record.starts += 1;
            Ok(record.screen)
        })
    }

    fn watch(&mut self, edges: &[Edge]) {
        self.kept.change(|record| record.watched = edges.to_vec());
    }

    fn release(&mut self) {
        self.kept.change(|record| record.releases += 1);
    }

    fn release_to(&mut self, edge: Edge, along: Along) {
        self.kept.change(|record| {
            record.releases += 1;
            record.released_to.push((edge, along));
        });
    }

    fn watch_own_input(&mut self, watch: bool) {
        self.kept.change(|record| record.watching_own_input = watch);
    }

    fn keep(&mut self) {
        self.kept.change(|record| record.keeps += 1);
    }

    fn stop(&mut self) {
        self.kept.change(|record| {
            if record.sink.take().is_some() {
                record.stops += 1;
                record.watched.clear();
                record.watching_own_input = false;
            }
        });
    }
}

#[derive(Default)]
struct EmulationRecord {
    running: bool,
    refusal: Option<input_emulation::Error>,
    starts: usize,
    stops: usize,
    emulated: Vec<Input>,
    entered: Vec<(Edge, Along)>,
    refuse_entry: bool,
    progress: bool,
    releases: usize,
}

/// An `InputEmulation` that keeps what was put in.
#[derive(Clone)]
pub struct FakeInputEmulation {
    kept: Arc<Observed<EmulationRecord>>,
}

impl FakeInputEmulation {
    pub fn new() -> Self {
        Self {
            kept: Observed::new(),
        }
    }

    /// Starting fails with `error`, as when the OS asks the user for a permission first.
    #[must_use]
    pub fn refusing(self, error: input_emulation::Error) -> Self {
        self.kept.change(|record| record.refusal = Some(error));
        self
    }

    /// Everything put into this computer, in order.
    pub fn emulated(&self) -> Vec<Input> {
        self.kept.lock().emulated.clone()
    }

    /// The session goes away just before the next crossing reaches the emulator.
    pub fn refuse_next_entry(&self) {
        self.kept.change(|record| record.refuse_entry = true);
    }

    /// Where the cursor was put as the pointer came in, in order.
    pub fn entered(&self) -> Vec<(Edge, Along)> {
        self.kept.lock().entered.clone()
    }

    /// How many times the core asked to release all input.
    pub fn releases(&self) -> usize {
        self.kept.lock().releases
    }

    pub fn starts(&self) -> usize {
        self.kept.lock().starts
    }

    pub fn stops(&self) -> usize {
        self.kept.lock().stops
    }

    pub fn wait_for_starts(&self, starts: usize) {
        self.kept
            .wait_until("the emulation starting", |record| record.starts >= starts);
    }

    pub fn wait_for_stops(&self, stops: usize) {
        self.kept
            .wait_until("the emulation stopping", |record| record.stops >= stops);
    }

    /// Waits until exactly `inputs` were put in.
    pub fn wait_for_emulated(&self, inputs: &[Input]) {
        self.kept
            .wait_until("the input being put in", |record| record.emulated == inputs);
    }

    pub fn wait_for_releases(&self, releases: usize) {
        self.kept.wait_until("all input being released", |record| {
            record.releases >= releases
        });
    }
}

impl Default for FakeInputEmulation {
    fn default() -> Self {
        Self::new()
    }
}

impl InputEmulation for FakeInputEmulation {
    fn take_progress(&mut self) -> bool {
        self.kept
            .change(|record| std::mem::take(&mut record.progress))
    }

    fn start(&mut self) -> Result<(), input_emulation::Error> {
        if let Some(error) = self.kept.lock().refusal.clone() {
            return Err(error);
        }
        self.stop();
        self.kept.change(|record| {
            record.running = true;
            record.starts += 1;
        });
        Ok(())
    }

    fn emulate(&mut self, input: Input) {
        self.kept.change(|record| {
            record.emulated.push(input);
            record.progress = true;
        });
    }

    fn enter(&mut self, edge: Edge, along: Along) -> bool {
        self.kept.change(|record| {
            if std::mem::take(&mut record.refuse_entry) {
                return false;
            }
            record.entered.push((edge, along));
            true
        })
    }

    fn release_all(&mut self) {
        self.kept.change(|record| {
            record.releases += 1;
            record.progress = false;
        });
    }

    fn stop(&mut self) {
        self.kept.change(|record| {
            if record.running {
                record.running = false;
                record.stops += 1;
            }
        });
    }
}
