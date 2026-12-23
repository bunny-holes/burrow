# Install Burrow

Use the same preview on both computers and connect them to the same network. To keep pairings
from an older debug build, follow the [migration steps](../CHANGELOG.md) before the first run.
On computers that support sharing, it starts automatically. Before [pairing](pairing.md),
check which computers should receive [what you copy](clipboard.md).

## Verify your download

Get the archive for your computer and `sums.txt` from the same [preview](https://burrow.xiyo.dev/download/).
Run the command for your system in the download folder. These examples use 2.0.0-next.1.

- **macOS (Apple silicon)** — `shasum -a 256 burrow-2.0.0-next.1-macos-arm64.zip`
- **Linux (x86_64)** — `sha256sum burrow-2.0.0-next.1-linux-x86_64.tar.gz`

Compare the result with the SHA-256 value beside that exact filename in `sums.txt`.
Stop if they differ. On Windows, or if no preview is listed, [build from source](build.md).

## macOS on Apple silicon

Unzip the verified ZIP, move Burrow.app to Applications and open it. This preview is signed
ad hoc, without Developer ID signing or Apple notarization. If macOS cannot verify the developer,
follow [Apple's first-launch guidance](https://support.apple.com/en-us/102445).
Only if you trust the source and verified the file, go to **System Settings → Privacy & Security**
after the first attempt, choose **Open Anyway** and confirm.

Allow **Accessibility** and **Input Monitoring** for **Burrow** when prompted to share the keyboard
and mouse. You may need to grant these permissions again after replacing an ad hoc build.

## Linux on x86_64

On Linux, you can open the window, find nearby computers and pair them. Keyboard, mouse and clipboard sharing are not available yet.

Use an X11 or Wayland desktop with glibc 2.35 or later, Fontconfig, X11/XCB, xkbcommon,
Wayland client libraries and a Vulkan driver. On Ubuntu 22.04 with Mesa, install the runtime
packages and run the verified archive as your regular user.

```sh
sudo apt install libfontconfig1 libx11-6 libx11-xcb1 libxcb1 libxkbcommon-x11-0 \
  libwayland-client0 libwayland-cursor0 libvulkan1 mesa-vulkan-drivers
tar -xzf burrow-2.0.0-next.1-linux-x86_64.tar.gz
cd burrow-2.0.0-next.1-linux-x86_64
./burrow
```

On X11 without a graphics driver, as in many virtual machines, Mesa 23 and older leave the window black.
Ubuntu 22.04 has Mesa 23.2. Use a Wayland session there, or a system with Mesa 24.0 or later.

See `README.txt` in that folder to install the optional desktop launcher and icon.

## Try 2.0 from source

[Build the same revision](build.md) of `main` on both computers. On Linux, run
`cargo run --locked -p burrow` from the repository root. On macOS, use [`cargo xtask try`](build.md)
to keep one signed `/Applications/Burrow.app`. On Windows, install the service first as described below.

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
