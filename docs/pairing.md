# Pair two computers

Say the laptop is to the left of the desktop. Start Burrow on both and open **Desk** on the laptop.

1. Find the desktop on the shelf below the board. Use **Place** (the up arrow), then choose
   the empty cell immediately to the right of the laptop. You can also drag the card there.
   Press Escape to cancel placement before choosing a cell.
2. Read the six digits on the laptop's card or below the board. On the desktop, check the name
   in the request and type or paste those digits. If another app is in front, open the notification to
   reach the dialog. Decline unexpected requests.
3. Look at both desks. The desktop now appears to the right on the laptop. On the desktop,
   the laptop appears to the left. [Move across the shared edge](desk.md) to try it.

The laptop makes up the code for this connection alone, and it never crosses the network. When you type it on
the desktop, both computers find out whether it was right, and until then neither trusts the other. So a
computer that only goes by the name of yours is not paired, whatever it answers: no request of its appears
on the screen in front of you. A connection that waits for its code carries pairing messages only.

Three wrong entries, two minutes, **Decline** or Escape end the request. The card returns to the shelf.
A computer whose code was not typed yet is back on the shelf when Burrow starts again. If each of you placed
the other, one of the two asks for the code.

## Pair without the code

Use these when nobody can type the code on the other computer: it has no screen in front of you,
or you reach it only over SSH or remote desktop. Both still need Burrow running for the signed-in user.

### Over SSH

If this computer can already sign in with `ssh <host>` without a password prompt (a key in your agent, the host
in your known hosts), Burrow can swap the two keys through it.

- **On the desk:** choose the computer's card. When a `Host` in `~/.ssh/config` has its name, the panel beside the
  board offers **Pair over SSH…** (the link button). Confirm the host in the dialog.
- **In a terminal:** `burrow pair --ssh <host>`. On a Mac, the command is
  `/Applications/Burrow.app/Contents/MacOS/burrow`. On Windows this is the way: Burrow's service has none of your SSH
  keys and hosts, so the desk there does not offer it, and the terminal runs `ssh` as you.

Burrow runs `ssh -T -o BatchMode=yes <host> burrow relay` with your own SSH config. SSH checks the host key as it
always does and never asks anything. If it would ask, the pairing stops and says so: run `ssh <host>` once in a
terminal first. Only the two public keys cross; no private key leaves either computer. When the pairing starts from a
card, the key that comes back over SSH must be the key that computer proved on the network connection. Otherwise
nothing is trusted. Each desk then has the other, beside each other, mirrored as with the code.

The other computer needs Burrow.app in `/Applications` on a Mac, Burrow's service on Windows, or `burrow` on its `PATH`
for SSH sessions. On Windows whoever signs in to the computer over SSH can ask its Burrow, as at its screen.

### By key

Each computer has a key: its fingerprint in full, shown in the panel beside the board in four lines.

1. On one computer, choose **Copy this computer's key** (the copy button), or run `burrow key`. Over Remote
   Desktop to a Windows computer, run the command: the button puts the key on the clipboard of the computer's own
   screen, not on yours.
2. Bring the text to the other computer, choose **Paste a key…** there, compare the key with the one the first
   computer shows, and confirm. Or run `burrow trust <key>`. `ssh <host> burrow key | burrow trust -` does both in one
   line.
3. Do the same the other way round, or pair over SSH from either side. The two pair as soon as each trusts the
   other.

A bare fingerprint works too: `burrow trust <64 hex digits> --name <name>`. `--replace` says the computer of the
same name already on the desk is this one under an old key, as **Replace the old one** does for the code.

## A computer with a new key

A computer that gets a new identity key asks again as a new computer. If its old key is still
on the desk under the same name and system, the request says so and offers
**Replace the old one**. Choose it only when the request comes from that same computer: the right code
then removes the old key from the desk, ends its trust, and puts the new one in its cell.
Burrow never decides this from the name alone.

## Rearrange or end a pair

The computer that placed the other one arranges the pair. Drag the other card on that desk.
The other side follows in the mirrored cell. This computer always occupies the centre of its own desk.

If another computer already occupies the mirrored cell, the two desks disagree. The arriving card uses
the nearest free cell or stays in its current cell. Both desks show a warning mark on the card and a line
below the board. Move or remove the computer in the way, or move the pair on the computer that arranges it.
The card then moves to the mirrored cell, and the desks agree.

Choose **Undo** on the placed shelf card on either computer to end the pairing on both.
Pairing again needs a new code. To change which computer arranges the pair, start again
from the other side.

To remove a computer that is no longer heard nearby, choose its card on the board.
Then choose the red trash button in the panel beside the board and confirm. The computer leaves the desk and stops
being trusted. For a computer still connected, ending the pairing removes it from both desks.

**Ignore** leaves a new computer dimmed on the shelf and declines requests from it.
Use **Restore** to make it available again.
