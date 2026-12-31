# The Burrow desk

Keyboard · Mouse · One desk. Arrange the computers as they stand in front of you.
The line across the cover reads the middle row of that same desk, one ring per place.

## Principles

The desk shows where the pointer can go. The shelf holds computers found nearby.
This computer stays in the centre. A cursor marks whose keyboard and mouse are in use.
Ink on quiet panels and a single orange signal make the distinction visible.

Burrow's Svelte draft came first. Its lines, marks, type and controls now live in
[saseon](https://github.com/bunny-holes/saseon). Burrow gives those parts their meaning.
These notes describe the draft. The [settings guide](../docs/settings.md) identifies controls
that are still disabled in the Rust build.

## Draft notes

### Lines

Draw each boundary with one solid 1 px line. A dash marks a break.
Only the ring around this computer has a heavy stroke.

### Corners

Cut a panel corner at 45 degrees and put crosshairs in square corners.
Buttons stay square unless they touch a cut corner. A button at the top right
takes the same top-right cut. A button at the bottom right follows that corner instead.

### A steady layout

Stack all states of a changing area in one grid cell. The largest state sets the size.
Show one at a time and keep the others invisible and inert. Button labels, status lines,
notice banners and tab panels can change without pushing their neighbours.

### Equal peers

There is no server or client. The draft describes computers agreeing on a shared layout
revision and control during the handshake. The plan now gives each pair one computer
that arranges it. Each desk shows the same relationship from its own centre.
Orange identifies the computer you are looking at. A cursor on the card and in the
toolbar identifies the computer whose physical input is in use. Cross any joined edge.
If two people move at once, local input wins on each computer.

### Symbols

Use one meaning per symbol throughout the window. Show the name on pointer hover
or keyboard focus. Give screen readers that same name.

### Encryption

Connections always use encryption. There is no off switch. The draft pairs X25519
with ML-KEM for a hybrid key exchange, costing just over a kilobyte at connection time.
Show the exchange method in the status line. The toolbar reads ML-KEM, X25519 if a
connection fell back, or a dash when there is no connection.

### Settings

Leave only choices Burrow cannot make for you. These cover ports, crossing a screen
edge, sharing the clipboard, reporting an oversized copy and automatic updates.
Updates are on by default. The switch explains that Burrow restarts immediately. Discovery, admitting
trusted computers, connecting and remembering computers by name happen automatically.
Apply switches immediately and numbers on leaving a field. Omit Save. Confirm a port
change because it interrupts connections. Burrow sets the clipboard limit and tells
the receiver when a copy exceeds it. Only that notice has a switch.

### At a glance

Reserve fixed widths on the right of the toolbar for connection count, the computer
in control, latency, listening port and key exchange. Changing numbers leave the
power button in place. The count takes every link, nearby or not; the latency is of the
computers that share this keyboard and mouse. Put latency on joins too. The waveform in the footer opens
a small debug window with more detail.

### Ports

Start in Auto and show only the range 24800–24809 in settings. Burrow takes the first
free port. Discovery carries the port in the mDNS record. The draft's address entry
tries the range in order and needs the port too when the other computer chose one manually.

### Plates

An orange plate marks this computer. A plain panel marks a connected computer
and hatching marks one that is offline. No colour means server. The dark plate in
the draft is for a floating tip.

### Found nearby

The shelf below the board has the same five columns and cell size. A new computer
offers Ignore and Place. Start placing or dragging it to light free cells in orange
and hatch occupied ones. An ignored computer stays on the shelf in a muted dashed
outline. Undo restores it.

### Pairing

Place a computer to show six digits on its card. Type them on the other computer.
The code never crosses the network. Three mistakes or two minutes count as a decline.
A decline returns the card to the shelf and raises a toast. Acceptance establishes
trust and mirrors the position on the other desk, using the nearest free cell if needed.
This computer always stays in the middle. Only the side that placed the pair can move it.
Trying to drag from the other side tells you where to move it. Either side can end the
pairing for both. Pairing again needs a new code.

### Notices

Five events appear inside the active window at the top right. A computer appears nearby,
connects, disconnects or ends a pairing, or a clipboard is too large to share. The last
explains an empty paste and can be muted. A pairing request opens a dialog. When the
window is inactive, minimised or in the tray, the OS draws notifications, including a
pairing request, with the computer name and one line of text. Crossing an edge stays quiet.

### Places

A place has a desk and one or more networks. Its mark has a burrow entrance cut out
of a shape you choose. Edit the name and mark together or change either one. Every tab shows
the current mark. When the router changes, the desk follows automatically. This
computer stays still while the others move between the board and the side panel.
Burrow needs no Wi-Fi name or location permission.

A dashed, crossed entrance means Outside. Sharing stays off until you add this
network to an existing place or create one. If the match is wrong, forget this
network from the toolbar. Deleting a place asks first and keeps the computers
paired.

### Elsewhere

Keep a computer that belongs to another place off the board. List it in the panel beside the
board, under its place. A dot in its ring means a link over Tailscale, with its round trip.
A dashed ring means no link, and the words say why: it does not answer, or it is not
reachable because Tailscale is off or not installed. A computer of this desk that is
somewhere else now keeps its cell, hatched as any that is offline. While Tailscale reaches
it, the panel lists it too. A laptop you carry can stand on the desks of several places.
Burrow uses the Tailscale already on this computer and only says how it is. Outside, the two
change sides. The room of the board goes to the computers elsewhere, and the panel holds this
computer, alone. A linked computer has a card with its place and round trip. A Windows
computer can open its screen from there. Those that do not answer wait on the shelf.

### Remote Desktop

Sharing needs the screens side by side. Remote Desktop needs only a link, so it opens a
Windows computer here or elsewhere, and only when you ask. Where Windows has it off, the
same button turns it on. It asks first, because every device on that network can then try to
sign in. An administrator's policy or Windows Home leaves nothing to press, so the inspector
says why. A computer that does not answer has no button either.

The window first asks who signs in, with an account of that computer. The password goes there
alone and is typed each time. The Burrow there says how to know its computer, so nobody is asked
to judge a certificate.

The remote screen fits its own window and follows it as it resizes. The title strip lets you
close the window or send Ctrl+Alt+Del, which the operating system normally intercepts. Nothing lies
over the other screen, except once: the first window says how to get the keyboard back, with
the four left modifiers that release captured input everywhere. Closing the window leaves its
programs running.

### Hold and confirm

A muted circle means off. The power symbol on orange means on. Hold to change state.
The pointer becomes a ring that fills over 0.8 seconds. Release early to cancel.
For a risky action such as removing a computer, ask again and focus Cancel first.

## State grammar

Read the five rings from the cover through to the shelf. A heavy ring with an orange
centre means this computer. A dot inside a thin ring means connected. A dashed ring
means offline. A sweeping ring means newly found. A small hollow ring marks an empty place.

A waiting card has a dashed edge and two groups of three digits. Selection adds four
orange brackets. The cursor stands independently of selection. A solid join connects
adjacent live cards horizontally or vertically. A broken join, a gap or a diagonal
gives the pointer no way through.

## Colour

Use saseon's default scheme. Its seven roles have eleven shades each. Secondary and
tertiary follow the surface greys. Pair ink and muted text with panels, onplate with
plate, and onaccent with accent. The system chooses light or dark. Burrow deepens
the light accent by one shade for marks on panel2 and by two for text on a panel.

## Type

Chakra Petch sets the wordmark, headings and display numerals. Inter Tight sets the
text. JetBrains Mono sets small spaced labels, addresses, codes and measurements.
The web draft falls back to Pretendard for Korean.

## Logo

Two ears rise out of a dark oval on an orange plate with the top-right corner cut.
The wordmark on the cover cuts the bottom right. Burrow owns the mark and its colours.
The site draws the same shapes using the scheme's tokens.

## What to leave out

Keep the showcase, demo buttons, notes and lab outside the app window.
Use sample computers only in the draft and Library stories. Leave missing facts empty,
stopped or marked with a dash. A control awaiting its action stays disabled.
Keep notices and toasts over the panel so they take no space in the layout.
