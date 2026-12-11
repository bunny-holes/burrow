//! The Discovery contract. A started adapter hears the computers nearby and tells them about itself; a stopped one
//! is taken off the network at once. Stopping what never started, or stopping twice, does nothing. An adapter may
//! hear its own record, and the shelf throws it away, so the checks look only for the computers they started.
//!
//! Each check takes `join`, which makes one new adapter on the same network, not started.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::Receiver;

use burrow_app::port::discovery::{Discovery, Event};
use burrow_domain::{Computer, ComputerId, ComputerName, Nearby, Os, PortNumber};

use super::{ears, wait_for};
use crate::build::port;

pub fn computers_nearby_hear_each_other(mut join: impl FnMut() -> Box<dyn Discovery>) {
    let studio = stranger("studio-mac", Os::Mac);
    let living = stranger("거실 PC", Os::Windows);
    let (mut studio_discovery, mut living_discovery) = (join(), join());

    let (studio_port, living_port) = (port(24801), port(24802));

    let studio_ears = start(studio_discovery.as_mut(), &studio, studio_port);
    let living_ears = start(living_discovery.as_mut(), &living, living_port);

    assert_heard_as_started(
        &wait_to_hear(&studio_ears, &living.id),
        &living,
        living_port,
    );
    assert_heard_as_started(
        &wait_to_hear(&living_ears, &studio.id),
        &studio,
        studio_port,
    );
    studio_discovery.stop();
    living_discovery.stop();
}

pub fn a_computer_that_stops_is_lost_nearby(mut join: impl FnMut() -> Box<dyn Discovery>) {
    let studio = stranger("studio-mac", Os::Mac);
    let living = stranger("거실 PC", Os::Windows);
    let (mut studio_discovery, mut living_discovery) = (join(), join());

    let studio_ears = start(studio_discovery.as_mut(), &studio, port(24801));
    start(living_discovery.as_mut(), &living, port(24801));
    wait_to_hear(&studio_ears, &living.id);

    living_discovery.stop();
    wait_to_lose(&studio_ears, &living.id);
    studio_discovery.stop();
}

pub fn stopping_what_never_started_does_nothing(mut join: impl FnMut() -> Box<dyn Discovery>) {
    let mut discovery = join();
    discovery.stop();
    discovery.stop();
}

pub fn stopping_twice_does_nothing(mut join: impl FnMut() -> Box<dyn Discovery>) {
    let mut discovery = join();
    start(
        discovery.as_mut(),
        &stranger("studio-mac", Os::Mac),
        port(24801),
    );
    discovery.stop();
    discovery.stop();
}

/// A computer no other test or Burrow shares an id with: on a real network the other test processes and any real
/// Burrow nearby are heard too.
fn stranger(name: &str, os: Os) -> Computer {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let id = format!(
        "contract-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    Computer {
        id: ComputerId::from_claim(&id).expect("a process id and a count are digits and dashes"),
        name: ComputerName::from_claim(name).expect("a test name has letters"),
        os,
    }
}

fn start(discovery: &mut dyn Discovery, computer: &Computer, port: PortNumber) -> Receiver<Event> {
    let (sink, ears) = ears();
    discovery
        .start(computer, port, sink)
        .expect("the network lets a computer start");
    ears
}

fn assert_heard_as_started(heard: &Nearby, started: &Computer, port: PortNumber) {
    assert_eq!(heard.computer, *started);
    assert!(
        !heard.addresses.is_empty(),
        "a computer heard says where it can be reached"
    );
    assert!(
        heard
            .addresses
            .iter()
            .all(|address| address.port() == port.get()),
        "a computer heard says where it listens: {:?}",
        heard.addresses
    );
}

/// Waits for `id` to be heard, skipping every other event: the computer's own record, or a stranger's, may come
/// first.
fn wait_to_hear(ears: &Receiver<Event>, id: &ComputerId) -> Nearby {
    wait_for(
        ears,
        &format!("{} to be heard", id.as_str()),
        |event| match event {
            Event::Heard(nearby) if nearby.computer.id == *id => Some(nearby),
            _ => None,
        },
    )
}

/// Waits for `id` to be lost, skipping every other event.
fn wait_to_lose(ears: &Receiver<Event>, id: &ComputerId) {
    wait_for(
        ears,
        &format!("{} to be lost", id.as_str()),
        |event| match event {
            Event::Gone(gone) if gone == *id => Some(()),
            _ => None,
        },
    );
}
