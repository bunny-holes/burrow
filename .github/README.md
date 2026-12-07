# Burrow

<img src="https://github.com/bunny-holes/burrow/raw/main/deploy/linux/io.github.bunny-holes.burrow.png" alt="Burrow icon" width="96">

**Burrow** is a free and open source keyboard and mouse sharing app.
Use the keyboard, mouse, or trackpad of one computer to control nearby computers,
and work seamlessly between them. It's like a software KVM (but without the video).

Burrow is a fork of [Deskflow](https://github.com/deskflow/deskflow).
It keeps what Deskflow does, including TLS encryption and clipboard sharing,
and adds native trackpad input from macOS to Windows.

> [!NOTE]
> Burrow is an independent fork. It is not affiliated with or endorsed by the Deskflow project.
> Please don't report Burrow problems to Deskflow.

## What Burrow adds

- **macOS trackpad to Windows**: when a Mac shares its trackpad with a Windows computer,
  Burrow sends the trackpad's touch contacts instead of mouse wheel events.
  Windows receives them as a precision touchpad, so scrolling and touchpad gestures behave the way Windows expects.
- **Find computers by name**: computers on the same network find each other by name with mDNS (Bonjour).
  Servers show up in the client's Nearby list, so you don't type IP addresses.
  This works only inside one local network.

Run Burrow on both computers to use the trackpad features.

## Install

### Windows

In PowerShell:

```powershell
irm https://github.com/bunny-holes/burrow/releases/latest/download/burrow-install.ps1 | iex
```

The script downloads the latest installer, checks it against `sums.txt`,
and installs it with the Microsoft Visual C++ runtime it needs.
Windows asks once for administrator rights because Burrow installs for all users.

### macOS

With [Homebrew](https://brew.sh):

```sh
brew install --cask bunny-holes/tap/burrow
```

Homebrew picks the Apple silicon build (macOS 14 or later) or the Intel build (macOS 12 or later).
Burrow is not notarized by Apple yet, so macOS blocks it the first time it opens.
Open it once, then choose **Open Anyway** in **System Settings > Privacy & Security**.

### Manual download

Installers for Windows, macOS, and Ubuntu are on the [Releases](https://github.com/bunny-holes/burrow/releases) page.
To build from source, follow Deskflow's [build guide](https://github.com/deskflow/deskflow/wiki/Building).

## License

Burrow is licensed under the GNU General Public License, version 2 only,
with an exception that allows linking with OpenSSL.
See [LICENSE](https://github.com/bunny-holes/burrow/blob/main/LICENSE) and
[LICENSES](https://github.com/bunny-holes/burrow/tree/main/LICENSES).
Burrow keeps the copyright notices of Deskflow, Synergy, and their contributors.
