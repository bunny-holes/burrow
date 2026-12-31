# Use the desk

The left tabs open **Desk**, **Settings** and **Log**. On Desk the orange card in the centre
is this computer. The shelf below the board holds computers found nearby. [Place and pair](pairing.md)
a computer before trying to cross to it.

## Keep a desk for each place

Computers stand in one order at home and in another at work, so each place has a desk of its own. Burrow knows a place by
the network: when the router changes, the desk changes by itself. The button beside the page's name in the toolbar says
where you are, on every page.

- **On a new network** the button says **Outside**, and Burrow shares nothing there: it keeps itself off the network, so no
  other computer finds it. Choose **Make this a place**, give the place a name and a mark, and place your computers. Only
  add a network you trust. If the network belongs to a place you have, as a cable and Wi-Fi at home may, choose
  **Existing place** instead.
- **Wrong place?** Open the button and choose **Forget this network**. Sharing here stops at once; the place keeps its desk.
- The same list renames a place, and deletes one after asking. Your computers stay paired, whatever you do to a place.

A pairing holds everywhere. A laptop you paired at home needs no new code at work: it waits on the shelf there, and shares
once you place it. Choosing a computer under **Elsewhere** says on which desks it stands and can end its pairing at every
place at once.

After updating from a build without places, the desk you had becomes a place named **Main** on the network you are on
then. Burrow reads the router's addresses to tell networks apart. No permission is needed, and it keeps only a hash of
them that means nothing on another computer. On Linux the system is not asked: one place holds for every network there.

## Reach a computer at another place

With [Tailscale](https://tailscale.com) on both, two paired computers find each other when they are apart: the one at work
from home, or either from a café. **Elsewhere** lists the computers of your other places and says how each is reached.

Outside your places, **Elsewhere** takes the room of the board. Open Remote Desktop from a linked Windows
computer’s card, or select any card to see its details. Computers that do not answer are on the shelf below.
**Here** shows this computer, the state of Tailscale and **Make this a place**. When you return to a known network,
its desk opens automatically.

- **Tailscale · 18 ms:** it is linked, and that is how long the way there and back takes. Choose a Windows computer to
  open its screen, or to turn Remote Desktop on there first, as the sections below say.
- **Not answering:** this computer knows where it is, but gets no answer. It is off or asleep, Burrow does not run there,
  or Tailscale is off there. Burrow tries again by itself.
- **Not reachable:** Tailscale is off on this computer, sharing is stopped here, or that computer never said where it
  answers. The Tailscale note says which.
- **Nearby, on the shelf:** it is on this network. Place it to share with it here.

Nothing needs to be set up. Two computers tell each other where they answer over Tailscale while they are connected at one
place, so after an update bring them together once, with Tailscale on. Your mouse, keyboard and clipboard are shared only
between computers at one place, never over Tailscale. Outside of every place Burrow still tells nobody on the network that
it is there, and takes only connections that come over Tailscale.

A laptop of this desk that you took along keeps its card here, hatched, and is listed under **Elsewhere** while it is
linked. Burrow uses the Tailscale that is on your computer. It contains none, and a computer that is not paired with yours
gets no connection over it.

## Move to another screen

Put the two cards side by side or directly above and below each other. A join between the cards
marks a shared edge. A hatched card is offline. A diagonal neighbour or a gap leaves no crossing.

Move the pointer through the joined edge and type in a window on the other computer. To return,
move back through the facing edge. The computer supplying the keyboard and mouse stays in control
while the pointer is away. The toolbar's **In control** field currently shows **No access**
when a local permission is missing and a dash otherwise. A broken join is closed to input.
Both desks say which computer needs permission. On a Mac, this computer's permissions always stand
below the inspector: Accessibility and Input Monitoring, each **On**, **Off** or **Checking…** (a dash
while sharing is stopped), with **Open Accessibility** and **Open Input Monitoring** to go to its
System Settings pane. The **Burrow** menu opens the same panes with **Open Accessibility Settings…**
and **Open Input Monitoring Settings…**.

A change of Accessibility shows up within a few seconds while sharing. macOS counts a change of Input Monitoring only
once Burrow starts again, and offers to do that itself. **Restart Burrow**, which stands there while Input Monitoring is
off, does it too. Until then the desk goes on saying what Burrow has.

## Use a Mac trackpad

Move the pointer onto the other computer before you start the gesture. Swipe up, down, left or right
with three or four fingers, according to the Mac's trackpad settings. You can also pinch or spread
your fingers, rotate in an app or use smart zoom. Burrow sends the movement as it happens, including
the final swipe speed.

A Mac receives system and app gestures as they are. Windows takes no touchpad input from another
program, so there each gesture does what the same gesture does on a Windows touchpad:

| On the Mac | On Windows |
| --- | --- |
| Scroll with two fingers | Scrolls both ways, with the Mac's momentum |
| Pinch in an app | Zooms the window under the pointer, as Ctrl and the mouse wheel do |
| Swipe between Spaces | Switches to the virtual desktop on that side when you lift your fingers |
| Mission Control | Opens Task View; swipe down to close it |
| Show desktop | Shows the desktop; pinch to hide it again |
| Launchpad | Opens Start |
| App Exposé, rotate, smart zoom | Nothing: Windows has no counterpart |

A short swipe that you draw back does nothing. The receiving system and app decide how to respond.
If control moves or the connection drops mid-gesture, Burrow cancels the gesture on the receiving
computer.

## Turn on Remote Desktop to a Windows computer

Choose the card of a connected Windows computer. Below the panel that describes it, Burrow says whether that computer
takes Remote Desktop connections. Its own Burrow reads this from Windows, so nothing has to be typed.

- **Remote Desktop is off:** choose **Turn on Remote Desktop** and confirm. The Burrow there allows the connections, turns on
  the firewall rules Windows has for them and requires signing in before a session starts. Any device on that
  computer's network can then try to sign in, so Burrow never does this by itself. Only a paired computer can ask.
- **Remote Desktop is on:** choose **Open Remote Desktop** to see that computer's screen in a window here, as the next
  section says.
- **An administrator's policy holds it off**, or the computer has **Windows Home**, which takes no such connections: Burrow
  says so and changes nothing.

To turn it off again, use **Settings › System › Remote Desktop** on that computer. A change made there shows on the
other desks after about ten seconds.

## Open a Windows computer's screen

Choose **Open** beside a connected Windows computer under **Remote Desktop** for this desk or **Elsewhere** for
another place. Outside your places, choose **Open Remote Desktop** on its card. You can also select the computer
and open it from its details. Its screen gets a window of its own. Burrow connects directly, so you need no other
Remote Desktop app.

1. Sign in with an account of that computer that has a password and is an administrator there or one of its Remote Desktop
   users: its name, `DOMAIN\name`, or the e-mail address of a Microsoft account. The password goes to that computer alone and
   is not kept, so you type it each time.
2. While the screen has the focus, your keyboard types there, shortcuts included. To get it back, hold the left Control,
   Shift, Option and Command (on Windows and Linux Ctrl, Shift, Alt and the Windows key), or press outside the screen. Keys
   the system keeps for itself, such as ⌘Tab, stay here.
3. **Ctrl+Alt+Del** in the title strip sends those three keys. On a Mac the right Option is the right Alt there, which types
   Hangul or English on a Korean Windows.
4. Resize the window to resize the remote screen. The whole screen stays in view.

So that the screen keeps up with you, Burrow asks Windows to leave out the animations of menus and windows, and to show only
the frame of a window while you drag it. Windows does so for this connection alone.

Burrow signs you in only to the computer it is paired with. The Burrow there says which certificate its Remote Desktop shows,
over the paired connection, and what answers has to show that one and have its key. Anything else is told neither your name
nor your password.

Close the window to leave: what runs there goes on. Signing out there ends it and brings the sign-in back. The screen goes on
while the two Burrows lose each other, as when one starts again; the strip says **Not reachable** meanwhile.

Windows lets one person use it at a time. While you are signed in over Remote Desktop, the computer's own screen shows its
lock screen. The window does not carry the clipboard, sound, files or several displays yet. The shared clipboard is the one
at the computer's own screen, so what you copy here cannot be pasted into the window.

## Close the window

On a Mac, Close puts the desk away, and the Debug window with it. Burrow goes on sharing, and a window
with another computer's screen stays until you close it. Burrow's icon stays in the menu bar: choose
**Open Burrow** there, or in Burrow's menu in the Dock, to bring the desk back. With no other window of
Burrow open, a press on Burrow in the Dock does it too. Opening Burrow again does the same: only one runs
at a time. To end Burrow and its sharing, choose **Quit Burrow** in the menu bar or the **Burrow** menu,
or press ⌘Q.

On Windows, Close ends only the window; Burrow's service goes on sharing. On Linux, Close quits Burrow.

## Take control back

To bring the mouse and keyboard home from either computer, choose **Bring the Pointer Back** in the
**Burrow** menu, or on a Mac in Burrow's menu in the menu bar or the Dock. Burrow lets go of what is
held down on the receiving computer and the sending computer releases its capture.

Use the receiving computer's own mouse or keyboard to take control there. To release captured
input immediately at the sending computer, hold all four **left** modifiers together.
The sending screen shows these keys near the bottom until the pointer comes back, even when
the desk window is put away. The keys work locally without waiting for the other computer to answer.

| Keyboard | Keys |
| --- | --- |
| Mac | Control + Shift + Option + Command |
| Windows | Ctrl + Shift + Alt + Windows |

On a paired Mac, crossing the edge asks macOS to wake the display and sends the mouse and
keyboard to the current session, including its lock screen. Unlock the Mac as usual. Burrow has
to be running in that session. It cannot start a powered-off Mac or handle the first login after
a restart. If the display stays off or macOS does not accept input, use the four keys above.

The pointer comes back if the connection drops, access is lost or the other computer goes **600 ms**
without answering. Even if it answers, Burrow brings the pointer back if the other system reports
no input for **1 second** after crossing or using the mouse. Typing alone does not restart
this timer because the system can hide keystrokes in password fields.
Once input gets through, you can leave the pointer still. If Burrow itself stops responding on
the sending computer, capture ends after **1 second**.

Releasing input keeps the pairing. To stop sharing altogether, hold the toolbar power button
for **0.8 seconds** until the ring fills. You can also focus the button and hold Space or Enter.
Releasing early cancels. Hold again to restart discovery and reconnect to the saved desk.
