<h1 align="center">
  <img src="crates/burrow/macos/icon.svg" width="90" alt=""><br>
  Burrow
</h1>

<p align="center"><strong>Keyboard and mouse sharing</strong></p>
<p align="center">
  <a href="https://github.com/bunny-holes/burrow/releases/download/v2.0.0-next.1/burrow-2.0.0-next.1-macos-arm64.zip"><strong>Download Mac ZIP · Apple silicon</strong></a> ·
  <a href="https://github.com/bunny-holes/burrow/releases/download/v2.0.0-next.1/sums.txt">SHA-256</a> ·
  <a href="https://burrow.xiyo.dev/download/">Install guide</a> ·
  <a href="https://burrow.xiyo.dev/draft/">Try the demo (Korean)</a> ·
  <a href="docs/README.md">Guides</a> ·
  <a href="README.ko.md">한국어</a>
</p>

**Preview next.1** lacks the [pairing security fix](CHANGELOG.md#unreleased). Use it only on a trusted network.

[![A pointer crosses from a laptop to a desktop monitor above one keyboard and mouse](site/src/lib/desk.svg)](https://burrow.xiyo.dev/)

Burrow shares a keyboard and mouse across computers on a local network. When the pointer crosses a screen edge,
keyboard input switches to the adjacent computer. The shared clipboard supports text and images.

## Choose a build

| Build | Where to start |
| --- | --- |
| [2.0.0-next.1 preview](https://burrow.xiyo.dev/download/) | Apple silicon Macs. [Verify the ZIP and grant input permissions](docs/install.md). |
| [Development build](docs/build.md) | Build the same revision of `main` on macOS and Windows. Install the [Windows service](docs/install.md) on each Windows PC. |

**Use the same build on both computers.** The development build uses `burrow/13` and cannot connect to next.1.
See the [security fixes and upgrade notes](CHANGELOG.md#unreleased) before switching. Linux input sharing is still in development.

## Connect two computers

1. **Choose a network.** Open Burrow on both computers on the same trusted network. On `main`, choose **Make this a place** if the toolbar says **Outside**.
2. **Arrange the desk.** Find the other computer on the shelf, choose **Place** and pick the cell beside yours that matches its physical position.
3. **[Pair](docs/pairing.md).** Check the name and enter the six digits on the other computer. Move across the shared edge to try it.

While sharing is on, [copied text and images](docs/clipboard.md) go to **every connected computer paired with yours**.
Hold the power button for 0.8 seconds to stop sharing. To reclaim the pointer, press the left Control, Shift, Alt and Meta keys together.

## Profiles and remote access

### [Desk profiles by place](docs/desk.md) · main

Arrange a desk for home and another for work. Burrow switches layouts when it recognizes the network.
Add Wi-Fi and Ethernet to the same place to keep one layout. On a new network, sharing waits until you choose a place.

### [Windows Remote Desktop (RDP)](docs/desk.md) · main

On a connected Windows PC that supports incoming RDP, enable Remote Desktop and choose **Open Remote Desktop**.
Sign in with a Windows account. The screen follows the window size, and the focused window receives your keyboard
and mouse input. The remote session does not yet carry clipboard data, sound, files or multiple displays.

### VNC · In development

VNC support is in development for viewing and controlling the desktop visible on the other computer.
Neither the preview nor `main` can open a VNC connection yet.

## Build from source

Debug and release builds share the same identity key, desk and permissions. To keep pairings from an
older debug build, follow the [migration steps](CHANGELOG.md) before the first run.

From a checkout of `main` with rustup and the [platform prerequisites](docs/build.md), run

```sh
cargo xtask dev
```

On a Mac with the team's Developer ID this keeps one signed `/Applications/Burrow.app`, whose permissions survive
the next build ([try a build on a Mac](docs/build.md)). Without it, Burrow opens only to look at.
Every developer task is a [cargo command](docs/build.md) like this one.

## Documentation

Start with the [documentation index](docs/README.md) for installation, screen guides, troubleshooting,
architecture, builds and releases. See also the [contributor guide](AGENTS.md).

## Licence

Burrow 2.0 is [GPL-3.0-or-later](LICENSE).
The fonts in `design/gpui/assets/fonts` are OFL-1.1. Parts of the site come from
[saseon](https://github.com/bunny-holes/saseon) under the [MIT licence](LICENSES/MIT.txt).
[REUSE.toml](REUSE.toml) records file licences.
