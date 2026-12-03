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

## Download

Burrow has no stable releases yet.
The [Burrow Windows Build](https://github.com/bunny-holes/burrow/actions/workflows/burrow-windows.yml) workflow
builds a Windows installer and a portable ZIP.
To build from source, follow Deskflow's [build guide](https://github.com/deskflow/deskflow/wiki/Building).

## License

Burrow is licensed under the GNU General Public License, version 2 only,
with an exception that allows linking with OpenSSL.
See [LICENSE](https://github.com/bunny-holes/burrow/blob/main/LICENSE) and
[LICENSES](https://github.com/bunny-holes/burrow/tree/main/LICENSES).
Burrow keeps the copyright notices of Deskflow, Synergy, and their contributors.
