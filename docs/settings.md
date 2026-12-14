# Settings

Open the gear tab to see the three settings groups. The current Rust build draws these controls
in their empty or off states. They are disabled. In particular, **an off-looking clipboard switch
does not mean clipboard sharing is off**.

| Group | Current behaviour |
| --- | --- |
| Network | Burrow selects an available UDP port from 24800–24809 and advertises it through mDNS. Read the selected port in the toolbar or Debug. |
| Switching screens | The [desk layout](desk.md) determines which edges connect. Going back over an edge takes a quarter-second push against it. Edge delay, double tap, relative movement and Scroll Lock controls are unavailable. |
| Clipboard | [Text sharing](clipboard.md) and oversized-copy notices are active during sharing on supported platforms. |

## What survives a restart

Burrow keeps the desk in `desk.toml` and its private identity in `identity.key` in the app data folder.
The startup log shows the folder. Debug and release builds share it, so switching between them
keeps the same desk and fingerprint.

On Windows the desk and the identity belong to the computer, not to one user: Burrow's service drives the screen
whoever is signed in, and before anyone is. They are in `%ProgramData%\io.github.bunny-holes.burrow`, which only
SYSTEM and the administrators can open. Burrow refuses a folder of that name that anyone else owns.

Keep the identity file private. Use the shelf's [Undo action](pairing.md) to end a pairing.
Stopping sharing keeps the saved desk.
