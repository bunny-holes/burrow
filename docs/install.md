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
- **Windows** — Install Burrow's service first, as in "Windows service" below, then open the desk with
  `burrow`. The input and text clipboard adapters are implemented. Testing on two real computers is still part of
  preview preparation.
- **Linux** — The GPUI window targets Wayland and X11. Input capture, input emulation and
  system clipboard sharing are unavailable in this build.

Sharing starts automatically. Before [pairing](pairing.md), check which computers should
receive [copied text](clipboard.md).

## Windows service

On Windows, `burrow` opens only the window. Burrow's core runs in the service **Burrow**, as SYSTEM, in the session
shown on the computer's own screen. Input from the other computers therefore reaches that screen even while you are
signed in over Remote Desktop, and it reaches the lock screen, the sign-in screen and elevation prompts too.

Build, then run this in a terminal opened with **Run as administrator**:

```powershell
cargo build --locked -p burrow
target\debug\burrow.exe service install
```

`service install` removes Burrow 1.x and any other service named Burrow, copies the program to
`C:\Program Files\Burrow\burrow.exe`, adds the inbound firewall rule **Burrow** for it on every network profile,
registers the service (automatic start, LocalSystem, restarted when it fails) and starts it. Run it again after each
build to put the new program in place.

Open the desk with `"C:\Program Files\Burrow\burrow.exe"`, so the window and the service run the same build. Whoever is
signed in to the computer can open it, at its screen or over Remote Desktop, one window at a time. A window that is open
when a Remote Desktop connection starts or ends stays: for some seconds it shows every computer offline, while the
service starts the core for the session now on the screen. When there is no desk to show, as when the service is not
running, a window says why.

Over Remote Desktop you set Burrow up, but the pointer and keys from the other computers still go to the computer's own
screen, not into the Remote Desktop window. With nobody signed in there is no window, but input from the other computers
still reaches the sign-in screen.

- `burrow service status` says whether the service runs, which program it runs, and which session is on the screen.
- `burrow service uninstall` stops and removes the service, its firewall rule and its program. This computer's
  identity and desk stay in `%ProgramData%\io.github.bunny-holes.burrow` (see [Settings](settings.md)).

## Apple silicon preview

When a [preview](release.md) is published, the [download page](https://burrow.xiyo.dev/download/)
lists its ZIP and `sums.txt`. Use the same preview on both computers.

Run `shasum -a 256 FILE` with the ZIP filename in place of `FILE`. Compare the result with
the digest beside that filename in `sums.txt`. Stop if they differ. Otherwise, unzip the file
and open Burrow.app.

The app has an ad hoc signature only, without Developer ID signing or Apple notarization.
See [Apple's first-launch guidance](https://support.apple.com/en-us/102445) if macOS cannot verify the app.
