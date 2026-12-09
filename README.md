# Burrow

Share one keyboard and mouse across your computers on the same network.

**Burrow 2.0 is being built on this branch.** It is a new app written in Rust, with a GPUI interface, and it shares no code, protocol or licence with Deskflow. There are no servers and no clients: every computer sees the same desk, and the one whose own mouse or keyboard is in use is in control.

- Design and plan: [`design/`](design/) ([plan](design/PLAN.md), [architecture](design/ARCHITECTURE.md))
- Rules for contributors and coding agents: [`AGENTS.md`](AGENTS.md)

## Burrow 1.x

Burrow 1.x was a fork of [Deskflow](https://github.com/deskflow/deskflow), licensed GPL-2.0-only. It gets no more changes. Its releases stay on the [releases page](https://github.com/bunny-holes/burrow/releases), and the source of each one is at its `v1.*` tag.

## Licence

Burrow 2.0 is licensed under the GNU General Public License, version 3 or later ([`LICENSE`](LICENSE)). The fonts in `design/gpui/assets/fonts` are under the SIL Open Font License 1.1. Every file's licence is recorded in [`REUSE.toml`](REUSE.toml).
