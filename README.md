# Burrow

A burrow is a rabbit's home underground. Burrow lets you use one keyboard and mouse across computers on the same network.

Put the computer to your right on the right side of your desk in Burrow. Move the pointer past the right edge
of your screen and keep working on the other computer. Move back across the same edge to return. Either
computer can take control with its own keyboard or mouse.

[한국어](README.ko.md) · [Visit burrow.xiyo.dev](https://burrow.xiyo.dev) for the desk, the [interface concept](design/CONCEPT.md)
and [downloads](https://burrow.xiyo.dev/download/).

**See it locally** with [`scripts/site.sh`](scripts/site.sh). Serve `target/site` with a static HTTP server
to read the [guides](docs/README.md), browse the [changelog](CHANGELOG.md) and try the Korean interface
draft at `/draft/`. The draft uses sample computers.

## What it does

Burrow 2.0 is a new app built from scratch with Rust and GPUI on `main`.

| Part | What you can do |
| --- | --- |
| [Desk](docs/desk.md) | Find nearby computers on the shelf and arrange them around this computer. |
| [Pairing](docs/pairing.md) | Put a computer on the desk and type the six-digit code on that computer. Burrow remembers the pair. |
| [Input](docs/desk.md) | Cross a shared edge to type, click and scroll. From a Mac, swipe, pinch or rotate on the trackpad. |
| [Clipboard](docs/clipboard.md) | Copy text and pictures to all paired, connected computers. |
| [Debug](docs/diagnostics.md) | Check latency, the listening port and the last clipboard size. |

Input and clipboard sharing are implemented for macOS and Windows.
On Linux, you can open the window, find nearby computers and pair them. Keyboard, mouse and clipboard sharing are not available yet.
Some controls are still disabled. See [Settings](docs/settings.md).

## Install

[Build from source](#build-from-source) until the first 2.0 preview is available for your platform.
The [download page](https://burrow.xiyo.dev/download/) lists published preview files.
Update both computers together. This build uses `burrow/10` and cannot connect to older builds. See [Install Burrow](docs/install.md) for platform details.

## Use the development build

1. Run the same build on both computers. Sharing starts when Burrow opens.
2. On the shelf, choose **Place** and pick an empty cell next to this computer. Enter the code on the other computer.
3. Move across the shared edge. To bring the pointer back, choose **Bring the Pointer Back**
   from the Burrow menu or the Mac Dock menu, or hold left Control, Shift, Alt and Meta together.
4. Hold the power button for 0.8 seconds to stop sharing. This also stops [clipboard sharing](docs/clipboard.md).

## Build from source

Debug and release builds share the same identity key, desk and permissions. To keep pairings from an
older debug build, follow the [migration steps](CHANGELOG.md) before the first run.

From a checkout of `main` with rustup and the [platform prerequisites](docs/build.md), run

```sh
cargo run --locked -p burrow
```

On macOS, run it this way only to look at it. To use the mouse and keyboard, install it with
`cargo xtask try` ([try a build on a Mac](docs/build.md)): it keeps one signed
`/Applications/Burrow.app`, whose permissions survive the next build.

## Documentation

Start with the [documentation index](docs/README.md) for installation, screen guides, troubleshooting,
architecture, builds and releases. See also the [contributor guide](AGENTS.md).

## Licence

Burrow 2.0 is [GPL-3.0-or-later](LICENSE).
The fonts in `design/gpui/assets/fonts` are OFL-1.1. Parts of the site come from
[saseon](https://github.com/bunny-holes/saseon) under the [MIT licence](LICENSES/MIT.txt).
[REUSE.toml](REUSE.toml) records file licences.
