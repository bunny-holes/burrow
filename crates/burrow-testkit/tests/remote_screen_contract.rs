//! The `RemoteScreen` contract on the fake.

use std::net::{Ipv4Addr, SocketAddr};

use burrow_app::port::remote_screen::{Host, Password, SignIn};
use burrow_domain::CertificateDigest;
use burrow_testkit::{FakeRemoteScreen, contract::remote_screen};

fn fake() -> (FakeRemoteScreen, FakeRemoteScreen) {
    let there = FakeRemoteScreen::of(
        Host {
            address: address(1),
            certificate: CertificateDigest::from_sha256([7; 32]),
        },
        SignIn {
            user: "ada".to_owned(),
            password: Password::new("correct horse".to_owned()),
        },
    );
    (there.clone(), there)
}

fn address(last: u8) -> SocketAddr {
    SocketAddr::from((Ipv4Addr::new(192, 168, 0, last), 3389))
}

#[test]
fn the_screen_is_shown_after_signing_in() {
    let (mut screen, there) = fake();
    remote_screen::the_screen_is_shown_after_signing_in(&mut screen, &there);
}

#[test]
fn a_change_leaves_the_other_tiles_as_they_were() {
    let (mut screen, there) = fake();
    remote_screen::a_change_leaves_the_other_tiles_as_they_were(&mut screen, &there);
}

#[test]
fn a_wrong_password_ends_it() {
    let (mut screen, there) = fake();
    remote_screen::a_wrong_password_ends_it(&mut screen, &there);
}

#[test]
fn a_computer_with_another_certificate_ends_it() {
    let (mut screen, there) = fake();
    remote_screen::a_computer_with_another_certificate_ends_it(&mut screen, &there);
}

#[test]
fn nobody_at_the_address_ends_it() {
    let (mut screen, there) = fake();
    remote_screen::nobody_at_the_address_ends_it(&mut screen, &there, address(2));
}

#[test]
fn what_is_put_in_arrives_in_order() {
    let (mut screen, there) = fake();
    remote_screen::what_is_put_in_arrives_in_order(&mut screen, &there);
}

#[test]
fn closing_ends_it_once() {
    let (mut screen, there) = fake();
    remote_screen::closing_ends_it_once(&mut screen, &there);
}

#[test]
fn closing_what_never_opened_does_nothing() {
    let (mut screen, _) = fake();
    remote_screen::closing_what_never_opened_does_nothing(&mut screen);
}

#[test]
fn opening_another_closes_the_first() {
    let (mut screen, there) = fake();
    remote_screen::opening_another_closes_the_first(&mut screen, &there);
}

#[test]
fn it_ends_when_the_user_signs_out_there() {
    let (mut screen, there) = fake();
    remote_screen::it_ends_when_the_user_signs_out_there(&mut screen, &there);
}

#[test]
fn another_size_is_shown() {
    let (mut screen, there) = fake();
    remote_screen::another_size_is_shown(&mut screen, &there);
}
