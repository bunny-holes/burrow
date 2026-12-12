# Burrow

A burrow is a rabbit's home underground. Burrow lets you use one keyboard and mouse across computers on the same network.

Put the computer to your right on the right side of your desk in Burrow. Move the pointer past the right edge
of your screen and keep working on the other computer. Move back across the same edge to return. Either
computer can take control with its own keyboard or mouse.

[Visit burrow.xiyo.dev](https://burrow.xiyo.dev) for the desk, the [interface concept](design/CONCEPT.md)
and [downloads](https://burrow.xiyo.dev/download/).

**See it locally** with [`scripts/site.sh`](scripts/site.sh). Serve `target/site` with a static HTTP server
to read the [guides](docs/README.md), browse the [changelog](CHANGELOG.md) and try the Korean interface
draft at `/draft/`. The draft uses sample computers.

## What it does

Burrow 2.0 is a new Rust and GPUI app in development on `next`. It shares no code, protocol or licence
with Deskflow. The following describes the development build.

| Part | What you can do |
| --- | --- |
| [Desk](docs/desk.md) | Find nearby computers on the shelf and arrange them around this computer. |
| [Pairing](docs/pairing.md) | Put a computer on the desk and type the six-digit code on that computer. Burrow remembers the pair. |
| [Input](docs/desk.md) | Cross a shared edge with the pointer and type on the other computer. |
| [Clipboard](docs/clipboard.md) | Copy text to all paired, connected computers. |
| [Debug](docs/diagnostics.md) | Check latency, the listening port and the last clipboard size. |

Input and clipboard sharing are implemented for macOS and Windows. Linux builds include the window
but lack those two features. Some controls are still disabled. See [Settings](docs/settings.md).

## Install

**For a stable install, choose a [1.x release](https://github.com/bunny-holes/burrow/releases/latest).**
`main` holds Burrow 1.x, the Deskflow fork. It gets no further changes. Its releases and `v1.*` source tags
stay available. Previews tagged `v2.0.0-next.N` are pre-releases and never become Latest, so the install
commands, winget and Homebrew keep giving the stable version. When 2.0.0 ships, `next` becomes `main`.

## Use the development build

1. Run the same build on both computers. Sharing starts when Burrow opens.
2. On the shelf, choose **Place** and pick an empty cell next to this computer. Enter the code on the other computer.
3. Move across the shared edge. To release captured input, hold left Control, Shift, Alt and Meta together.
4. Hold the power button for 0.8 seconds to stop sharing. This also stops [clipboard sharing](docs/clipboard.md).

## Build from source

From a checkout of `next` with rustup and the [platform prerequisites](docs/build.md), run

```sh
cargo run --locked -p burrow
```

On macOS, use `scripts/bundle-macos.sh` for a bundle with its own permissions and notifications.

## Documentation

Start with the [documentation index](docs/README.md) for installation, screen guides, troubleshooting,
architecture, builds and releases. See also the [contributor guide](AGENTS.md).

## Licence

Burrow 2.0 is [GPL-3.0-or-later](LICENSE). Burrow 1.x remains GPL-2.0-only.
The fonts in `design/gpui/assets/fonts` are OFL-1.1. Parts of the site come from
[saseon](https://github.com/bunny-holes/saseon) under the [MIT licence](LICENSES/MIT.txt).
[REUSE.toml](REUSE.toml) records file licences.
