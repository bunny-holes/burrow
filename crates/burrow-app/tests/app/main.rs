//! What the core decides, one module for each subject. Most call `update` alone; `run` and the end of `remote_screen` run
//! the loops, with fakes for the ports.

mod airdrop;
mod clipboard;
mod connections;
mod control;
mod dialing;
mod identity_key;
mod input;
mod input_safety;
mod keeping_the_desk;
mod keys;
mod notices;
mod pairing;
mod places;
mod placing;
mod remote_desktop;
mod remote_screen;
mod round_trips;
mod run;
mod sharing;
mod tailscale;
mod together;
mod trust;
mod update;
