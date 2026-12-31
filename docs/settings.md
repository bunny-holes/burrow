# Settings

Open the gear tab and choose **Updates → Automatic updates**. The switch is on by default.
Turn it off to stop checks, cancel a download or discard a pending update. Burrow saves your
choice immediately in `automatic-updates` in its data folder.

## Automatic updates

The Apple silicon and Windows x64 releases of Burrow check [GitHub Releases](https://github.com/bunny-holes/burrow/releases)
30 seconds after launch and every six hours after that. Turning the switch back on checks immediately.
A preview can move to a newer preview or a stable release. A stable build stays on stable releases.
On Windows the service applies this choice to the whole computer, even when the window is closed.
Ordinary source builds and platforms without a release package save the choice without contacting GitHub.

**Burrow restarts as soon as the update is ready**, even during keyboard and mouse sharing.
It releases held keys and buttons first. Your desk and pairings stay in place. If sharing was on,
Burrow reconnects to compatible computers. If sharing was off, it stays off. Two previews with
different protocols can reconnect once both computers have updated to compatible versions.

If a check, download or verification fails, the current app keeps running and tries again in an hour.
If macOS asks for permissions again, follow the [installation guide](install.md).

## Other settings

The other three groups are disabled. **An off-looking clipboard switch does not mean clipboard sharing is off.**

| Group | Current behaviour |
| --- | --- |
| Network | Burrow selects an available UDP port from 24800–24809 and advertises it through mDNS. Read the selected port in the toolbar or Debug. |
| Switching screens | The [desk layout](desk.md) determines which edges connect. Edge delay, double tap, relative movement and Scroll Lock controls are unavailable. |
| Clipboard | [Text and picture sharing](clipboard.md) and oversized-copy notices are active during sharing on supported platforms. |

## What survives a restart

Burrow keeps your [places](desk.md) with their desks in `desk.toml` and its private identity in `identity.key` in the app
data folder.
The startup log shows the folder. Debug and release builds share it, so switching between them
keeps the same desk and fingerprint.

On Windows the desk and the identity belong to the computer, not to one user: Burrow's service drives the screen
whoever is signed in, and before anyone is. They are in `%ProgramData%\io.github.bunny-holes.burrow`, which only
SYSTEM and the administrators can open. Burrow refuses a folder of that name that anyone else owns.

Keep the identity file private. Use the shelf's [Undo action](pairing.md) to end a pairing.
Stopping sharing keeps the saved desk.
