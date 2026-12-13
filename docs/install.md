# Install Burrow

## Try 2.0 from source

To keep pairings from an older debug build, follow the [migration steps](../CHANGELOG.md) before the first run.

Until the first preview is available for your platform, [build the same revision](build.md)
of `main` on both computers. Connect them to the same network. With rustup and the platform
prerequisites installed, run this from the repository root.

```sh
cargo run --locked -p burrow
```

- **macOS** — Install and open the build with [`cargo xtask try`](build.md) instead. It
  keeps one signed `/Applications/Burrow.app` and says which permissions are on. Allow Accessibility and Input
  Monitoring for **Burrow** when asked. Debug and release builds share these permissions.
- **Windows** — Run the built executable. The input and text clipboard adapters are implemented.
  Testing on two real computers is still part of preview preparation.
- **Linux** — The GPUI window targets Wayland and X11. Input capture, input emulation and
  system clipboard sharing are unavailable in this build.

Sharing starts automatically. Before [pairing](pairing.md), check which computers should
receive [copied text](clipboard.md).

## Apple silicon preview

When a [preview](release.md) is published, the [download page](https://burrow.xiyo.dev/download/)
lists its ZIP and `sums.txt`. Use the same preview on both computers.

Run `shasum -a 256 FILE` with the ZIP filename in place of `FILE`. Compare the result with
the digest beside that filename in `sums.txt`. Stop if they differ. Otherwise, unzip the file
and open Burrow.app.

The app has an ad hoc signature only, without Developer ID signing or Apple notarization.
See [Apple's first-launch guidance](https://support.apple.com/en-us/102445) if macOS cannot verify the app.
