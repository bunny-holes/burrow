# Install Burrow

## Stable 1.x

Open the [latest stable release](https://github.com/bunny-holes/burrow/releases/latest).
Choose the asset that matches your system and processor. For example, the
[1.28.1 release](https://github.com/bunny-holes/burrow/releases/tag/v1.28.1) includes these files.

| System | Package |
| --- | --- |
| macOS | Open the DMG for Apple silicon (arm64) or Intel (x86_64). |
| Windows x64 | Run the MSI installer or unpack the portable ZIP. |
| Ubuntu Resolute x86_64 | Open the DEB with the package installer. |

The rest of this guide covers 2.0. Keep the same generation on both computers. The new Rust app
cannot connect to the 1.x Deskflow fork.

## Try 2.0 from source

[Build the same revision](build.md) of `next` on two computers on the same network.
The first preview is still in preparation. The version shown in the window identifies the build,
even when no matching release has been published.

- **macOS** — Launch the app bundle. Allow Accessibility and Input Monitoring when asked.
  A debug bundle appears as **Burrow Dev** and has its own permissions.
- **Windows** — Run the built executable. The input and text clipboard adapters are implemented.
  Testing on two real computers is still part of preview preparation.
- **Linux** — The GPUI window targets Wayland and X11. Input capture, input emulation and
  system clipboard sharing are unavailable in this build.

Sharing starts automatically. Before [pairing](pairing.md), check which computers should
receive [copied text](clipboard.md).
