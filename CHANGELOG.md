# Changelog

Changes to Burrow that people or other apps see, newest first. The form is
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the versions are
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). A change that breaks something says so in bold, with how
to move.

## [Unreleased]

## 2.0.0 - 2026-12-31

### Security

- Burrow reads up to 100 messages a second from each unpaired connection after the first 64. Pairing lifts
  this limit. Clipboards stay on the same desk. Pairing requests still appear in the window, with at
  most one OS notification every 10 seconds. Burrow logs the first 100 copies of a line in 10 seconds and counts
  repeats. At 4 MiB it starts a new log and keeps only the previous file. (#188)
- A computer you place is trusted only once the code this computer shows was typed on it. Before, only the other
  computer checked the code, and this one took its word: a modified build on the same network, under the name of one of
  yours, was paired as soon as you placed it, got your clipboard and could take control. Now each connection has a code
  of its own, both computers find out whether the one typed is right, and it never crosses the network. Whoever does not
  know it has three guesses at six digits, and only while the code is shown. Giving a computer's key, pasted or over
  SSH, still stands for the code. (#126)
- A computer that is not paired can no longer fill this one's memory. Burrow used to read a whole clipboard, up to
  32 MiB, before it looked at who sent it, up to four at once on each of any number of connections; nothing leaked and
  nothing was pasted. Now a clipboard is left unread until the two are paired, one on its way is let go of when the
  pairing ends, and at most 64 computers that are not on the desk are connected at once. (#143)
- Burrow answers nobody once sharing is stopped or this computer left a place. Before, it held on to the port it had
  listened on and told whoever asked that something listens there, though it let nobody in. (#185)

- On Windows the firewall lets in only what Burrow listens to: UDP 24800–24809, and 5353 for the computers nearby. Before,
  the rule opened every port to the program. A new installation is open on private and domain networks and not on those
  Windows takes for public; `burrow service install` and `burrow service status` say so when this computer is on one.
  `--networks all` or `private`, and `--allow-from <addresses>`, choose whom to let in, and what you leave out stays as the
  rule there has it, one you narrowed by hand included. (#127)
- On Windows, `burrow service install --secure-desktop off` leaves the lock screen, the sign-in screen and elevation
  prompts to whoever is at the computer. Otherwise a paired computer can use them too, as before. A newer build keeps the
  choice, and `burrow service status` and the window say how it is. (#128)

### Added

- Apple silicon and Windows x64 releases check GitHub Releases for signed updates by default. Burrow releases
  the keyboard and mouse and restarts as soon as an update is ready, even while sharing.
  Turn off **Automatic updates** in Settings to stop checks and cancel pending updates.
  Install 2.0.0 manually if you use next.1. (#195)

- While your mouse and keyboard control another computer, the sending screen shows which four keys
  to hold together to bring them back. The hint stays readable in light and dark modes until control returns. (#68)

- The core logs at `warn`, once for each kind until input is put in again, when the OS refuses input Burrow puts in:
  motion, a button, a key, the wheel, scrolling or a gesture. The line names the kind only, never a key or a
  position. (#105)
- **Every place has a desk of its own.** Burrow knows by the network whether you are at home or at work, and opens the desk
  you arranged there. The button beside the page's name says where you are. On a new network Burrow shares nothing and
  keeps itself off it until you choose **Make this a place**, or add the network to a place you have. A computer you
  paired once stands on any desk without a new code. Places are renamed and deleted in the same list, and deleting one
  ends no pairing. No permission is needed: the router tells networks apart, and only a hash of its addresses is kept.
  Computers of other places are listed under **Elsewhere**. (#135)
- **Paired computers reach each other over Tailscale**, from wherever they are. Two computers that both have Tailscale on
  tell each other their addresses there while they are together, and find each other again when they are apart, from any
  network. **Elsewhere** says how long the way takes, or that a computer does not answer, and below the list whether
  Tailscale is on here. Remote Desktop opens over it.
  The mouse, the keyboard and the clipboard are not shared over it: nobody sees the other screen. Burrow uses the
  Tailscale you have and contains none, and a computer you have not paired gets no connection over it. Connect the two at
  one place once with this build, so that each hears where the other is. (#185)
- Choosing the card of a connected Windows computer says whether it takes Remote Desktop connections, and **Turn on
  Remote Desktop** turns it on from there, after asking. The Burrow on that computer reads and changes Windows's own
  settings: connections allowed, the firewall's Remote Desktop rules on, and signing in before a session starts
  required. Only a paired computer can ask, and Burrow never turns it on by itself. Where a policy holds it off, or
  on Windows Home, it says why. (#133)
- **Open Remote Desktop** shows the screen of a connected Windows computer in a window of its own, and your keyboard and
  mouse go there while it has the focus. Burrow connects itself, from a Mac, Windows or Linux; no other Remote Desktop app
  is needed. Burrow on that computer says which certificate its Remote Desktop shows, so Burrow signs you in to that
  computer and no other, and never asks you to judge a certificate. The password goes to that computer alone and is not
  kept. The screen follows the size of the window, the title strip sends Ctrl+Alt+Del, and the four left modifiers
  together give the keyboard back. The clipboard, sound, files and several displays are not carried into the window yet.
  Beside the board, **Remote Desktop** lists the computers whose screen can be opened, whichever card is chosen. What
  moves comes in H.264 where Windows sends it, decoded in hardware on a Mac, and Windows is asked to leave out its
  animations. (#130, #159, #163)
- The interactive draft opens a place panel from the Windows tray or Mac menu bar. Try sharing, Remote
  Desktop and returning the pointer without opening the desk. (#140)
- In the interactive draft, each place has its own mark. Several networks can open the same desk.
  Forgetting a network stops sharing there. Deleting a place keeps its computers paired. (#135)

### Changed

- Remote Desktop always fits the whole screen to the window. The Fit and 1:1 buttons are gone. (#135)

- Outside your places, the board shows computers linked over Tailscale. Open Remote Desktop from a Windows card.
  Computers that do not answer stay on the shelf. **Here** shows this computer and the state of Tailscale. (#135)

- The site and desk illustration have plain backgrounds without the dot grid.
- The site reuses cached fonts when moving between pages and keeps text in place if a font arrives late.
- The homepage and both READMEs link directly to the Apple silicon preview ZIP. They show a looping desk animation and describe place profiles, Windows Remote Desktop
  and VNC development. The homepage includes a pause control. The Mac app and website share a new rabbit icon.
- The whole window is made of [saseon](https://github.com/bunny-holes/saseon)'s parts now, the design system Burrow shares
  with its sibling apps, and only the logo is drawn by Burrow itself. Buttons, fields, lists, dialogs and what is told
  look and work the same everywhere in it. What you may notice: a notice and a toast both stay for five seconds, Tab
  reaches them last in the window, and Escape or their close button closes them. Up and Down go along the tabs at the
  side, and Space or Return opens the page. The power button is a little smaller. (#64)
- On Windows, a Mac's trackpad gestures now do what the same gesture does on a Windows touchpad. They went in as touch
  before, which Windows takes only with its touch gestures turned on, and in use did nothing. A swipe between Spaces
  switches the virtual desktop when the fingers lift, Mission Control opens Task View and a swipe down closes it, show
  desktop and Launchpad show the desktop and open Start, and a pinch zooms the window under the pointer as Ctrl and the
  mouse wheel do. App Exposé, rotation and smart zoom do nothing on Windows. Scrolling is as before. (#105)
- On a Mac, Burrow has the menus and keys of a Mac app: Settings… ⌘, and Hide in the application menu, Close ⌘W, the Edit
  menu, Desk, Log and Enter Full Screen under View, and Minimize ⌘M, Zoom and Cycle Through Windows ⌘` under Window.
  Close, from the menu, a key or the system, does to the desk what its own Close does, and ends any other window alone.
  On Windows and Linux that key is Alt-F4. (#63)
- The code to pair is typed in a text field: paste it with or without the space, select, undo and redo. (#63)
- **Building from source has one set of commands, and the old names are gone.** Every one is `cargo xtask` and a word.
  The whole check is `cargo xtask verify`, and `cargo xtask check` is Clippy alone now. `cargo xtask try` is
  `cargo xtask dev` or, with hosts, `cargo xtask mac --install [host…]`, `cargo xtask bundle` is `cargo xtask mac`, and
  `scripts/site.sh` is `cargo xtask site`. `cargo xtask desktop --install` builds and installs the Windows service, and
  `cargo xtask dist` makes the release packages. What was built stays in `target` for the next command, and what none
  uses any more is removed, so the folder no longer grows by gigabytes; run `cargo xtask clean` once. The
  [build guide](docs/build.md) lists them. (#154, #170)
- Building from source takes Rust 1.101.0, which rustup installs by itself. (#170)
- **Burrow now connects with `burrow/14` and advertises `v=14` nearby. 2.0.0-next.1 and earlier builds cannot
  connect.** Install the same new build on every computer; on Windows run `burrow service install` from it. Your desk
  and pairings are kept. A computer you placed with an earlier build is trusted even if its code was never typed there,
  so take any you do not know off the desk. (#126, #130, #133, #185)
- A computer whose code was not typed yet is back on the shelf when Burrow starts again. When each of two computers
  placed the other, one of them asks for the code; before, they were paired without one. (#126)
- **Burrow shares only at a place.** The desk you have becomes a place named Main on the first network this build finds
  itself on, so there nothing changes. On any other network open Burrow once and say which place it is. (#135)
- **`desk.toml` holds your places, each with its desk, and an earlier build cannot read it.** The desk of an earlier
  build is read and kept anew by itself. (#135)
- **On Windows, the window and Burrow's service speak pipe protocol 13, and refuse a build that speaks another.** Run
  `burrow service install` from the new build, as after every build. (#72, #128, #130, #133, #135, #146, #157, #185)
- On Windows, `burrow service install` puts Burrow's folder on the system's `Path`, and beside `burrow.exe` a `burrow.com`,
  the same program for a terminal. `burrow` then works in every terminal opened from then on: the shell waits for it,
  shows what it says and gets its exit code. Without anything more it opens the desk and leaves the terminal. Before,
  the commands said nothing in a terminal. (#83)
- Computers that come and go tell less. What several do within three seconds is one notice, "3 computers". A computer
  found nearby is told once while Burrow runs, however often it leaves and comes back. A connection that drops and is back
  within ten seconds, as when Burrow there starts again, tells nothing. Nobody is told as disconnected when it is this
  computer that leaves the network. (#157)

### Fixed

- Crossing to a paired Mac now requests display wake and sends mouse and keyboard input to
  the lock screen of the signed-in session. The connection alone does not wake the display. (#68)

- The pointer comes back when a peer answers but stops reporting input for a second after a crossing
  or mouse action. Typing alone does not restart that timer because a password field can hide key
  events from the input observer. (#68)

- On a Mac, closing the desk puts away the desk and the Debug window alone. Before, Close hid the whole app, so a window
  with another computer's screen went too, and all of them came back whenever the app came forward, which some window
  managers do at once. The desk comes back with **Open Burrow** in the menu bar or, now, in Burrow's menu in the Dock, and
  with a press on the Dock's icon while no other window of Burrow is open. (#162)
- On a Mac, turning Reduce Motion on or off in System Settings shows in Burrow at once. Before, it took until Burrow came
  to the front again. (#64)
- On a Mac, turning Accessibility on or off in System Settings shows on the desk within a few seconds, and the other
  computers hear of it. Before, Burrow went on with what it was when it started: it kept telling the others that they
  could be in control here, and held on to the mouse and keyboard, which can stall the input of the whole Mac. macOS
  counts a change of Input Monitoring only once Burrow starts again, so the desk says so while it is off and offers
  **Restart Burrow**. (#161)
- Two computers no longer stay apart when the addresses heard first do not answer, as when a VPN or a Tailscale subnet
  route covers the local network's IPv6. An address heard while a computer is being dialed is tried too, one that does
  not answer takes two seconds instead of five, and a computer on the desk that answered nowhere is dialed again every
  ten seconds while it is heard nearby. Before, it stayed offline until it was heard anew or Burrow was opened again.
  (#144)
- Two computers on each other's desks find each other again after a connection that broke at once, and both say how it is.
  Before, neither dialed again when a connection closed within five seconds, as on a network that comes and goes, and a
  computer whose Burrow had died was refused for as long as the other held its old connection. A computer could also be
  shown as connected though it had taken this one off its desk, or though the connection was long gone. (#179)
- Moving the card of a computer while its code is typed there no longer asks for the code once more and leaves the two
  desks apart. (#179)
- Burrow tells that a computer connected or disconnected only while that is so. (#179)
- A pairing that the other computer ended while this one was away is told right after Burrow starts too. Before, that
  computer went from the desk without a word. (#185)
- On Windows, **Copy this computer's key** and **Paste a key…** work. Before, the window dropped what they asked for
  before it reached Burrow's service, and nothing happened. The window now reads the key itself, so nothing else on
  the clipboard leaves it. (#146)
- On macOS and Linux, opening Burrow while it runs brings its window forward, also from the menu bar, instead of
  starting a second one. Two raced for the mouse and keyboard and for the desk file, and took two ports. When the one
  that runs is an earlier build or does not answer, a window says so. (#72)
- On Windows, opening Burrow while its window is open brings that one forward too. When another person has the window
  open, a window says so, as before. (#72)
- On Windows, `burrow key`, `burrow trust` and `burrow pair --ssh` reach Burrow's service, for whoever is signed in to the
  computer, at its screen, over Remote Desktop or over SSH. Before, no Burrow answered them. `burrow pair --ssh` runs
  `ssh` in the terminal, with your keys and hosts, which the service does not have. Another computer's
  `burrow pair --ssh` finds Burrow on a Windows computer without a change to its `Path`. (#83)
- On a Mac, the notice that AirDrop makes the pointer stutter stays for as long as it is true. Before, it was missing on
  a connection over IPv6 when macOS sent from another of the Mac's addresses than the one the other computer had
  reached, which it does with a new one every day. (#102)

## 2.0.0-next.1 - 2026-12-24

The first Burrow 2.0 [preview](docs/install.md) is a ZIP for Macs with Apple silicon. Check it against `sums.txt`
before opening it. The app is signed ad hoc, without Developer ID signing or Apple notarization, so macOS may ask for
Accessibility and Input Monitoring again each time you replace it with a new preview.
On Windows, [build from source](docs/build.md) and install the service. Linux is not supported yet; the entries
below that name it are about builds from source. (#136)

### Upgrading from a development build

- **Burrow now connects with `burrow/10` and advertises `v=10` nearby. Earlier builds, including `burrow/9`, cannot
  connect.** Install the same new build on every computer; on Windows run `burrow service install` from it. Keep your
  desk and pairings. (#125)
- **Debug and release builds are now the same app, with the same name, identity key, desk and permissions.**
  To keep the pairs you made with a debug build, quit Burrow and move `identity.key` and `desk.toml` together
  before you first run the new build. Back up any files of the same name in the release folder first.
  On macOS, move them from `~/Library/Application Support/io.github.bunny-holes.burrow.dev` to
  `~/Library/Application Support/io.github.bunny-holes.burrow`. On Windows, move them from
  `%APPDATA%\bunny-holes\burrow.dev\data` to `%APPDATA%\bunny-holes\burrow\data`.
  If you leave the files where they are, pair those computers again. On macOS, turn on Accessibility and
  Input Monitoring for **Burrow** in place of **Burrow Dev**. (#59)
- **On Windows, this computer's identity key and desk move to `%ProgramData%\io.github.bunny-holes.burrow`, which only
  SYSTEM and the administrators can open.** To keep your pairings, install the service, then in a terminal opened
  with **Run as administrator** under the account that ran Burrow before, run `Stop-Service Burrow`, copy
  `identity.key` and `desk.toml` from `$env:APPDATA\bunny-holes\burrow\data` into that folder (copy rather than move, so
  they take the folder's access list), and run `Start-Service Burrow`. If you leave them, pair this computer again.
  (#74)
- **On Windows, `burrow` opens only the window, and only while Burrow's service runs.** Install the service once, from a
  terminal opened with **Run as administrator**: `burrow service install`. Then open the desk with
  `"C:\Program Files\Burrow\burrow.exe"`. (#74)
- **On Windows, the window and Burrow's service speak pipe protocol 3, and refuse a build that speaks another.** The
  snapshot the core sends has a new field, so a window and a core of two builds of one version would otherwise misread
  each other. To move: run `burrow service install` from the new build, as after every build, and open the desk with
  `C:\Program Files\Burrow\burrow.exe`. (#100)

### Pairing and control

- Placing a computer on one desk is enough to pair the two. The computer placed asks its user in a dialog over the
  window, "<name> wants to share this keyboard and mouse", for the six-digit code the other computer shows on its card
  and under the board ("Enter 482 913 on <name> to pair."). The right code places the asking computer on this desk too,
  in the mirrored cell, and keeps the desk. A wrong code says so and how many tries are
  left; three wrong codes or two minutes decline. Escape and the Decline button decline at once. A computer the user
  ignored is declined without asking. (#42)
- When a computer is declined, the computer that asked shows the toast "<name> declined." and puts its card back on the
  shelf. (#42)
- The pairing code never crosses the network. Right after TLS, the two computers swap a random number each on a stream
  of their own, the dialer promising its number by its SHA-256 before it hears the other's, and each reads the code
  from the two fingerprints and the two numbers. A computer in the middle has one chance in a million of making the
  two codes match. Until the code is typed, a connection carries only the pairing: no input, desk or clipboard. (#42)
- When a computer asks to pair and the desk already has another computer with the same name and system, the dialog
  says so and offers "Replace the old one". Checked, the right code takes the old one off the desk, so it is trusted no
  more, and puts the new one in its cell. Burrow never replaces a computer by its name alone: a computer that got a new
  identity key, such as after #60, is replaced only when its user says it is the same computer. (#66)
- When the cell a pairing asks for is taken, both desks show that they disagree, instead of one desk quietly using
  another cell. The card gets a warning mark ("Desks disagree: …"), and the line under the board says what is in the
  way and what settles it, on both computers. Once the cell is free, the card moves into it and the desks agree. (#66)
- Choose a card on the board to see it in the inspector, and use the inspector's trash button to take it off the desk
  after a question. This removes a computer that is no longer heard nearby: it leaves the desk and is trusted no more.
  For a computer still connected, it ends the pairing on both desks. Escape or Cancel keeps it. (#66)
- Two new notices: a computer asks to pair, and a computer ended the pairing. While the window is active the dialog
  stands for the first; while it is not, the OS notification brings the window to the dialog. The second shows like
  the others and leads to the shelf. (#42)
- On a Mac that another computer controls, the pointer keeps up after the network stalls. Movements that arrived together
  undid each other, so the pointer lagged and snapped back. (bunny-holes/jeopseon#50)
- Choose **Bring the Pointer Back** in the Burrow menu or the Mac Dock menu. The computer in control releases
  its capture and the other releases all held keys and buttons. If Burrow stops responding on the computer in
  control, the capture ends after a second. Earlier builds also offered this command in a floating window
  on both computers showing where the pointer and keyboard were. (#78, #121)

### Platform features and tools

- Copying a picture shares it as text is shared: a screenshot or an image copied on one computer can be pasted on every
  connected, paired computer, up to 32 MiB of PNG and 40 million pixels. The mouse and keyboard go ahead of a picture
  on its way, and a newer copy takes the place of one that has not arrived. A copy with both text and a picture gives
  its text, and copied files stay on their computer. (#125)
- On a Mac, Burrow has an icon in the menu bar: **Open Burrow** brings the window back, **Bring the Pointer Back** and
  **Quit Burrow** do what they do in the app menu. (#123)
- On Windows, the taskbar and Explorer show Burrow's logo for its window and `burrow.exe`, as the Dock does on a
  Mac, instead of the default program icon. (#115)
- On macOS, a notice below the inspector says that AirDrop makes the pointer stutter while AirDrop lets nearby
  devices find this Mac and a connection to another computer goes over Wi-Fi. Its button **Open AirDrop & Handoff**
  opens that pane of System Settings; Burrow never changes the setting. Burrow reads AirDrop every two seconds while a
  connection stands, and then which interface each connection leaves by now, so the notice goes once AirDrop is off or
  the last connection over Wi-Fi has moved to Ethernet or closed. (#100)
- A Mac in control sends trackpad swipes, pinches and rotations as the fingers move, plus smart zoom.
  The receiving computer cancels an open gesture if control moves or the connection drops. (#61)
- On macOS, Burrow.app writes its log to `~/Library/Logs/Burrow/burrow.log` as well as standard error, so the log of
  an app opened from Finder or the Dock can be read; Console lists it. Each start begins a new file and keeps the one
  before as `burrow.previous.log`. A bare `burrow` run from a terminal keeps to standard error. (#70)
- `burrow --check-permissions` on macOS prints whether Burrow has Accessibility and Input Monitoring, and where to
  allow each that is off. macOS answers for whatever started it, a terminal or ssh, so start it through `open`. (#70)
- A `burrow` started on macOS outside `Burrow.app`, as `target/debug/burrow` is, warns in its log that macOS would give
  the permissions to that one file, and points to `cargo xtask try`. (#70)
- `cargo xtask try [host…]` is the one way to try a build on real Macs. It signs the bundle with the team's Developer
  ID, installs it as the only `/Applications/Burrow.app` on this Mac and on each host over ssh, opens it with `open`,
  and says per Mac which permissions are on. `--reset-permissions` starts the permissions over; `--dry-run` builds,
  signs and prints what it would do. (#70)
- On Windows, Burrow drives the computer's own screen. The service **Burrow** runs Burrow's core as SYSTEM in the
  session shown on the screen, and starts it there again when the screen moves to another session. Input from the
  other computers reaches that screen even while you are signed in over Remote Desktop, and it reaches the lock
  screen, the sign-in screen and elevation prompts. `burrow service install`, `burrow service uninstall` and
  `burrow service status` put the service on the computer, take it off and say how it is. `install` replaces
  Burrow 1.x and any other service named Burrow, and lets the program through the firewall with the rule **Burrow**.
  The terminal commands of #73 (`burrow key`, `burrow trust`, `burrow pair --ssh`) do not reach the core in the
  service yet (#83). (#74)
- Pair two computers without the code, when nobody can type it on the other one. **Pair over SSH…** in the panel
  beside the board (offered when a `Host` of `~/.ssh/config` has the computer's name) or `burrow pair --ssh <host>` runs
  `ssh -T -o BatchMode=yes <host> burrow relay` with the user's own SSH config, keys and known hosts, swaps the two
  public keys, and places each computer on the other's desk, mirrored as with the code. SSH never asks; when it would,
  nothing is trusted and the toast or terminal says to run `ssh <host>` once. A key that comes back over SSH must be
  the one the card's computer proved on its network connection, or nothing is trusted. (#73)
- **Copy this computer's key** and **Paste a key…** in the panel, and `burrow key` and `burrow trust <key> [--name
  <name>] [--replace]` in a terminal: a pasted key is asked about, with the whole key to compare, before it is trusted.
  `ssh <host> burrow key | burrow trust -` trusts the other computer in one line. The two pair once each trusts the
  other. (#73)
- The panel beside the board shows each computer's key, its whole fingerprint in four lines of four groups, on both
  desks. (#73)
- The running app takes these commands from a terminal of the same user only: a Unix socket in the data folder on
  macOS and Linux, a named pipe on Windows that only this user may open and that the terminal checks this user made.
  On Windows, a terminal opened by SSH outside the signed-in session reaches the Burrow running in it. (#73)
- Read the website and guides in English or Korean and switch languages on the same page. (#57)
- Explore three desk states, the interface concept and downloads from GitHub Releases on the Burrow website. (#56)
- A homepage, user and developer guides, and the changelog build locally with the interactive draft at `/draft/`. (#54)

### Removed

- **`scripts/bundle-macos.sh` and `scripts/check.sh` are gone.** Run `cargo xtask check` for the checks. To try a
  build on a Mac, run `cargo xtask try`: its first run zips every other copy of Burrow outside a `target` folder
  into `~/BurrowBackup/` and removes it. `cargo xtask bundle` makes the bundle alone and signs it with the team's
  Developer ID from `BURROW_SIGN_IDENTITY` or the keychain; without one it stops. `--ad-hoc` signs ad hoc, for the
  preview workflow. (#70)
- **The Burrow 1.x releases, tags and Homebrew cask are gone.** Until a 2.0 preview is available for your platform,
  [build from source](docs/build.md) at the same commit on both computers. (#58)

### Changed

- What cannot be undone is red: the trash button in the panel beside the board (remove a computer, or end its pairing),
  and the question asked before a computer is removed or its pairing ends, whose icon and go-ahead button take the red
  fill. Dimmed, as for this computer, the trash button stays grey. The question before pairing over SSH is unchanged.
  (#103)
- On Windows, whoever is signed in to the computer can open Burrow's window, over Remote Desktop as at its screen. An
  open window stays when a Remote Desktop connection starts or ends, or the service starts again: it shows every
  computer offline for some seconds and goes on with the next core. Before, the window closed, and inside a Remote
  Desktop session it did not open. The pointer and keys from the other computers still go to the computer's own screen.
  (#131)
- A program that puts the same copy on the clipboard twice within a second sends it once. (#125)
- **On a Mac, Close no longer quits Burrow.** It hides the window, and the mouse, keyboard and clipboard stay shared.
  Bring the window back from the menu bar or the Dock. To quit, choose **Quit Burrow** in the menu bar or the app menu,
  or press ⌘Q. Windows and Linux are as before. (#123)
- The pointer comes onto the next computer's screen at the same height it left: crossing at the top of one screen
  comes in at the top of the other, at the middle at the middle, whatever the two screens' sizes. The place is a
  fraction of the whole screen along that edge, measured over all of a computer's displays. Coming back and handing on
  to a third computer do the same. Before, the pointer went on from wherever the other computer's cursor was. (#117)
- A Mac that takes the pointer back from another computer lets the trackpad move its cursor again at once, so a
  stroke that keeps going no longer stops for a moment at the edge. Burrow follows jeopseon `main` at `b00709f`
  (jeopseon #43). (#113)
- The pointer can cross back immediately. For 300 ms after it came onto a computer, that
  edge used to give it back and stop it there, so a hand that kept moving stalled and had to push again. (#111)
- Burrow draws with saseon 0.6.0 and reaches GPUI only through it (`saseon-gpui` under the name `gpui`, the platform as
  `saseon::platform`). The window looks the same; a screen reader now hears a tooltip's words, and the question before
  removing a computer is an alert dialog. (#109)
- Burrow follows saseon `main` at `95005a3`. What people see: the offer to replace an old pairing is a checkbox,
  every focus ring is drawn in saseon's ring colour, a question (trust or confirm) opens as saseon's alert dialog over
  the window, and the window's border with its corner marks is saseon's. Tab moves through the pairing dialog and the
  desk as before; Escape answers no or closes the dialog. (#107)
- Burrow takes saseon's `main` at `efbb2a0`. saseon now keeps the debug and pointer windows shown while another app
  is in front, so Burrow no longer does it itself, and its window keys no longer paint three see-through plates;
  nothing Burrow draws changes. (#84)
- The desk window's three buttons are now keys in one plate, cut like the window, with every symbol always shown.
  The key under the pointer lights up, the key you hold turns orange, and its name shows below it. On macOS the third
  key takes the window to full screen and back, as the green button does, in place of Zoom. (#64)
- Decline in the pairing dialog is drawn by saseon's button: its icon sits 2 px closer to the word, and when the
  keyboard reaches it the button shows saseon's ink focus ring and underline in place of the orange ring. (#64)
- Double-click the desk window's title bar to maximise or restore the window on Windows and Linux. On macOS,
  your title bar setting decides whether to fill the desktop, zoom, minimise or do nothing. Double-clicking
  never enters full screen. On macOS and Linux, you can now drag the window from either end of the title bar.
- Desk, Settings and Log now fill the width of the tab strip. You can click right up to either edge, and the
  selected tab's accent bar meets the window frame.
- The desk window's title bar changes colour when you hover over it, and a tooltip names the window button under the
  pointer. The buttons sit on the left on macOS and on the right on Windows and Linux.
- Protocol 6 introduced a pairing message for a blocked cell. A `burrow/5` peer would interpret it
  as a broken connection. If a computer appears twice (an old key and a new one), remove the old card
  from the inspector after updating. (#66)
- Since protocol 5, keys travel as USB HID usages from the keyboard page instead of Linux evdev codes.
  They identify the position of a key. Mouse buttons travel by name
  (left, right, middle, back, forward); a wheel and smooth scrolling carry both axes at once; and a key the computer in
  control repeats travels as a repeat. The separate modifiers input is gone: the receiving computer works its
  modifiers out from the keys it holds. (#44)
- Burrow captures and puts in the mouse and keyboard through the `input` module of our own crate jeopseon
  ([bunny-holes/jeopseon](https://github.com/bunny-holes/jeopseon), MIT OR Apache-2.0) instead of mousehop's input
  crates. A held key repeats as fast as the computer in control repeats it: the receiving computer never repeats a
  key by itself. Input Burrow puts in is marked, so the pointer put in reaching an edge is told apart from this
  computer's own pointer crossing it, and on Windows, as on macOS, using the computer's own mouse or keyboard takes
  control back. The macOS prompts for Accessibility and Input Monitoring come from jeopseon. (#44)
- `BURROW_LOG` opens the input module's lines with `jeopseon::input`, which says only its errors otherwise, in place
  of `mousehop_input_capture` and `mousehop_input_emulation`. (#44)
- Since protocol 4, pairing messages tell a computer where it stands, accept or decline a request and
  end a pairing. Computers that were placed on each other's desks stay paired without a code; one placed on
  only one desk asks for the code. (#42)
- Each desk has its own computer in the centre cell, always, and its card cannot be moved. A desk kept by an earlier
  build is moved as a whole so this computer stands in the centre, and a computer pushed past the board goes to the
  free cell nearest the edge it went past. (#42)
- Only the computer that placed the other arranges the two. Its moves are sent, and the other desk mirrors them: right
  there is left here, top there is bottom here. On the other computer that card cannot be dragged, nudged or swapped;
  a press says "This card is arranged on <A>, so only <A> moves it." in a toast. Taking the card off the desk with
  the shelf's undo button, on either computer, ends the pairing on both and drops the trust: the other computer has
  the card taken off too and a notice, and pairing again asks for the code. (#42)
- Two desks always agree on which side each computer stands, so the pointer comes back the way it went. Desks kept by
  earlier builds that disagree are put right on connect: the cell on the arranging computer wins, and the log says so.
  When each desk had placed the other on its own, the computer with the smaller fingerprint arranges. (#42)
- `desk.toml` writes `arranged_by = "it"` under a computer that arranges the two itself. Without it this computer
  arranges, so files from earlier builds read as before. (#42)
- Protocol 3 added `KeepAlive`. The computer in control sends it while holding down a key or button. (#41)
- The earlier move to saseon 0.4.0 (`bd1145e`) in the app and draft preserved the changes Burrow had already
  taken from saseon's `main` (#26, #27, #30). (#32)
- The look of the window is checked by text the tests keep instead of pictures beside the draft: the contrast of the
  colours Burrow picks on saseon's tokens, and every Library story's accessibility tree, boxes and scene in light and
  dark, drawn with no GPU and no window. Pictures beside the draft are made only for the last comparison before a
  release. saseon's `test-support` feature is taken in the tests only. (#26)
- Lines, rings and marks stand out more against the panels. Burrow takes saseon's `main` at `3e40036`, in the app and
  in the draft: `hair` is surface 500 in both looks (`#88888e`, was `#a1a1a1` in light and `#65656b` in dark), the
  light accent is a step darker (`#ed5f1e`, was `#f16222`), and the faint rings (offline, set aside) keep 75% of their
  colour instead of 60%. An ignored computer's ring is drawn in `muted` instead of `hair`. (#26)
- Every colour Burrow picks on saseon's tokens now has the contrast WCAG 2.2 asks, in light and dark, in the app and in
  the draft. Burrow takes saseon's `main` at `68c0305`, where light `muted` is a step darker (`#5a5a5f`, was
  `#65656b`). On `panel2` the accent's marks (the open tab's bar, a free cell, a live join, a board card's focus ring
  and brackets) are primary 600 in light (`#d54e19`), and the log's count of warnings, the accent as text, is primary
  700 in light (`#b13c16`); dark keeps the accent. An ignored computer's name is `muted` instead of `hair`, a join
  that is down is `muted` at 75% instead of `hair`, and a taken cell's hatching is `muted` at 80% instead of 55%.
  (#27)
- Burrow follows the `main` branch of saseon and jeopseon instead of their tags, in `Cargo.toml` and in the draft's
  `design/package.json`; the locks keep the commit. This takes saseon 0.3.1, which changes nothing Burrow draws. (#22)
- Computers nearby are told about this one and found through the `discovery` module of
  [jeopseon](https://github.com/bunny-holes/jeopseon), which wraps the same mDNS crate as before (mdns-sd 0.22). The
  service and its TXT stay the same, so builds from before and after find each other. A record that breaks a rule of
  DNS-SD, such as a control character in a TXT value, is no longer heard. (#20)
- A computer nearby is also dialed on the IPv6 link-local addresses it was heard on, through the interface each was
  heard on, after its other addresses; one heard only on link-local addresses is heard and dialed too. This takes
  jeopseon's `main` at `aa9350c`: its advertiser and browser share one mDNS daemon instead of running one each, and
  this computer no longer tells its own IPv6 link-local addresses, which mdns-sd told on every interface, not only
  their own. So two Burrow computers still reach each other on IPv4 or on IPv6 that is not link-local. (#24)
- A toast is an alert to assistive technology, as saseon's notifications now are (it was a status); toasts pushed
  together stack at the top right, the newest over the others.

### Fixed

- On Windows, when `burrow` has no desk to show, a window says why: the service is not running, a window is open
  already, or the window is another build than the service. Before, started from its icon, nothing appeared. (#131)
- The clipboard is shared from the first copy after Windows starts. Burrow took a clipboard nothing was copied to yet for
  a failure and neither sent nor took a copy until it was started again. (#125)
- The troubleshooting guide names a known macOS issue: from a Mac on Wi-Fi, the pointer stutters and jumps while
  AirDrop is discoverable, because macOS keeps taking the Wi-Fi radio off the network's channel. It says to turn
  AirDrop off while using Burrow. (#98)
- `cargo xtask try` goes on when Launch Services already forgot a build left in a `target` folder. Before, a second
  try stopped there, after it had quit the running Burrow and before it installed the new one. (#90)
- A Mac in control keeps the other computer however its own cursor drifts. Before, a capture still ended every second
  or two when the cursor ran a few points farther than the last motions explained, and control came back to the Mac in
  the middle of what the user was doing. The hidden cursor is now put back on every motion for as long as the capture
  lasts (bunny-holes/jeopseon#37). (#88)
- On a Windows computer with no mouse attached, the pointer put in is drawn, on the sign-in screen too. Before, it
  moved and clicked unseen. Burrow turns on MouseKeys there, as Deskflow does, and leaves it on
  (bunny-holes/jeopseon#36). (#88)
- On Windows the core starts when this computer's folder under `%ProgramData%` is already there. Before, the service
  made the folder and every core it started then ended at once, so the desk never ran, and running `burrow service
  install` a second time failed: the check for a folder already there compared the wrong error code. (#86)
- A Mac in control keeps the mouse and keyboard on the other computer for as long as the user wants. Before, the capture
  ended by itself within a second of ordinary movement and the Mac's own cursor moved again: jeopseon took each motion
  that moved the cursor before it was put back for a hold that failed (bunny-holes/jeopseon#30). The captured cursor is
  now put back on every motion and, on a Mac, hidden while Burrow is not in front, through a private property of macOS
  that a later macOS may take away (bunny-holes/jeopseon#33). Why each capture ended is now in the log at `info`, under
  `jeopseon::input::capture`, with no key code and no position. (#75)
- The pointer no longer crosses to a computer that cannot put input in and send it back. Both desks
  explain missing permissions. On a Mac, Desk always lists Accessibility and Input Monitoring as on,
  off or checking, each with a button to its System Settings pane, and the Burrow menu has Open
  Accessibility Settings… and Open Input Monitoring Settings…. Burrow checks again while sharing, and
  the list follows without a restart. Losing permission, going silent or failing to put input in after
  crossing brings the pointer home. For an immediate local return, hold the four left modifiers
  (Control + Shift + Option + Command on a Mac). (#68)
- Burrow no longer opens a console window on Windows: it is a GUI program there, in debug and release builds alike.
  The log also goes to `%LOCALAPPDATA%\Burrow\logs\burrow.log`, and the previous run's stays beside it as
  `burrow.previous.log`. An error that stops Burrow at start is in the log too. (#76)
- The title bar's hover colour now reaches both edges inside the window frame and follows the cut at the top right.
- A hover no longer stays after the pointer leaves the window, and a part without an ID shows its hover as soon as
  the pointer enters it. Burrow takes GPUI 0.3.0 with zed-industries/gpui#427 and saseon `449abbe`. (#52)
- On macOS both cursors could move together during remote control. If the local cursor drifts, Burrow now
  tries to return it to the edge where it crossed. If the drift persists, Burrow releases the keys and mouse
  buttons on the other computer and returns control to this Mac. The local cursor may still be visible while
  Burrow is in the background. (#50)
- On a Mac receiving input, Burrow now ignores repeats of modifier keys and Caps Lock from another computer,
  such as a Windows PC. These repeats could trigger a shortcut again or toggle Caps Lock. Ordinary keys still
  repeat at the sending computer's rate. (#47)
- If the input emulation thread itself panics, the panic hook no longer waits 300 ms for that same thread to
  release keys and mouse buttons. Release builds abort without unwinding, so automatic release in this case
  is not guaranteed. (#47)
- After 400 ms of silence Burrow releases held keys and mouse buttons and keeps the pointer where it is. Late
  repeats and releases are ignored until a fresh press. When a second connection replaces the one carrying input,
  Burrow releases the keys and buttons and returns control to each computer. The two stay paired. (#45)
- A key could stay down on the computer the pointer was on and type itself until that computer restarted (seen
  between two Macs). lan-mouse 0.4.0's macOS key repeat could miss the key's release, and then put in nothing else,
  letting go included. mousehop's crates end the repeat and let go of the key. (#41)
- The computer the pointer is on lets go of every key and button put in when the connection closes, when the computer
  in control has said nothing for 400 ms while something is held (it says it is still there every 100 ms while it
  holds anything), when sharing stops and when Burrow quits. On panic the hook attempts to release them. (#41)
- Using the mouse or keyboard of the computer the pointer is on takes control back there: what was put in is let go,
  and the computer in control is told to give the pointer back. On macOS what Burrow puts in is told apart from what a
  person does by where each comes from. (#41)
- Input that comes faster than 4,000 a second is let go of and dropped, and control comes back. (#41)
- On macOS Burrow asks for Accessibility and Input Monitoring the first time it shares. While they are missing the
  toolbar's In control fact says "No access", and Burrow tries again every 2 seconds, so allowing them works without
  starting Burrow again. The log says when Universal Control is on, which moves the pointer between nearby Macs as
  well; Burrow only reads that setting. (#41)
- The log no longer has GPUI's "RefCell already borrowed" error each time Burrow starts, nor when the debug window
  opens. On macOS the desk window and the debug window now open hidden, their system frame comes off once GPUI has
  finished opening them, and then they show, so the resize that taking the frame off makes reaches GPUI. Nothing is
  drawn differently. (#38)
- A screen reader reads the plain lines it used to skip: the name in the title bar, the version in the footer, the
  debug window's title, and on the Settings page the name over the port choice, the range box's dash while there is no
  port, and the names over the two number fields. GPUI 0.3.0 puts no plain text in the accessibility tree, so each of
  these lines is now wrapped in saseon's `a11y::static_text`, and a line drawn in capitals is read in sentence case.
  Burrow takes saseon's `main` at `3348cc0`, where the ask dialog reads its detail under its title too. Nothing is
  drawn differently. (#30)

### Earlier development builds

- Before protocol 9, each of `burrow/3` through `burrow/8` advertised its own version (`v=3` through
  `v=8`) and required all computers to update together. Versions 7 and 8 kept the desk and pairings.
  (#41, #42, #44, #66, #68, #61, #117)
- Before jeopseon (#44), Burrow captured and put in the mouse and keyboard through mousehop's input crates 0.17.1
  ([jondkinney/mousehop](https://github.com/jondkinney/mousehop), a fork of lan-mouse, GPL-3.0-or-later) instead of
  lan-mouse's 0.4.0. A key held down repeated at the receiving computer's own key repeat settings, and Caps Lock no
  longer repeated. On Windows the capture kept working after Windows took its hooks away, and no edge was crossed
  while the screen was locked. When the OS ended the capture, the pointer and keyboard came back as with the release
  keys. (#41)
- Earlier builds returned the pointer to this computer when it reached the same edge again within 300 ms
  to prevent bouncing. (#41) The delay was removed in #111.

[Unreleased]: https://github.com/bunny-holes/burrow/commits/main
