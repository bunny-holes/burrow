# Install Burrow

## Stable 1.x

Choose a file on the [download page](https://burrow.xiyo.dev/download/). It reads the
[latest stable release](https://github.com/bunny-holes/burrow/releases/latest) at build time.
The following files come from [v1.28.1](https://github.com/bunny-holes/burrow/releases/tag/v1.28.1).

| System | File | How to open it |
| --- | --- | --- |
| Apple silicon | `burrow-1.28.1-macos-arm64.dmg` | Open the disk image and drag Burrow to Applications. |
| Intel Mac | `burrow-1.28.1-macos-x86_64.dmg` | Open the disk image and drag Burrow to Applications. |
| Windows x64 | `burrow-1.28.1-win-x64.msi` | Run the installer. It needs the Visual C++ runtime. |
| Windows x64 | `burrow-1.28.1-win-x64-portable.zip` | Extract the entire archive and run `burrow.exe`. |
| Windows x64 | `burrow-install.ps1` | Review the script and run it in PowerShell to install the runtime and latest stable MSI. |
| Ubuntu Resolute x86_64 | `burrow-1.28.1-ubuntu-resolute-x86_64.deb` | Open the DEB in the package installer. |

Before opening a download, get `sums.txt` from the same release. Substitute the filename for
`FILE` in `shasum -a 256 FILE` on macOS, `Get-FileHash FILE -Algorithm SHA256` in PowerShell
or `sha256sum FILE` on Ubuntu. Compare the result with the SHA-256 digest beside the filename.
Stop if they differ.

On macOS the app has no Developer ID signature or Apple notarization. If macOS cannot verify
the developer, try opening it once. Only if you trust the source and have verified the file,
choose **Open Anyway** in **System Settings → Privacy & Security** and confirm.
See [Apple's first-launch guidance](https://support.apple.com/en-us/102445).

The rest of this guide covers 2.0. Keep the same generation on both computers. The new Rust app
cannot connect to the 1.x Deskflow fork.

## Try 2.0 from source

[Build the same revision](build.md) of `next` on two computers on the same network.
Until a [2.0 pre-release](release.md) is available for your platform, use a source build.
The macOS preview workflow produces an Apple silicon ZIP with an ad hoc signature only.
Unzip it and open Burrow.app after checking the file as above. The version shown in the window identifies the build,
even when no matching release has been published.

- **macOS** — Launch the app bundle. Allow Accessibility and Input Monitoring when asked.
  A debug bundle appears as **Burrow Dev** and has its own permissions.
- **Windows** — Run the built executable. The input and text clipboard adapters are implemented.
  Testing on two real computers is still part of preview preparation.
- **Linux** — The GPUI window targets Wayland and X11. Input capture, input emulation and
  system clipboard sharing are unavailable in this build.

Sharing starts automatically. Before [pairing](pairing.md), check which computers should
receive [copied text](clipboard.md).
