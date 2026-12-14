# Use the desk

The left tabs open **Desk**, **Settings** and **Log**. On Desk the orange card in the centre
is this computer. The shelf below the board holds computers found nearby. [Place and pair](pairing.md)
a computer before trying to cross to it.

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
and **Open Input Monitoring Settings…**. A change there shows up while sharing, without a restart.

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

## Take control back

While the mouse and keyboard are away from their own computer, a small window stands over every other
window on both computers. It says where they are and has **Bring the pointer back**. On the receiving
computer the pointer is there to press it: Burrow lets go of what is held down there and tells the
sending computer, which releases its capture. The **Burrow** menu has **Bring the Pointer Back** too,
and on a Mac so does Burrow's menu in the Dock.

Use the receiving computer's own mouse or keyboard to take control there. To release captured
input immediately at the sending computer, hold all four **left** modifiers together.
This works locally without waiting for the other computer to answer.

| Keyboard | Keys |
| --- | --- |
| Mac | Control + Shift + Option + Command |
| Windows | Ctrl + Shift + Alt + Windows |

Burrow also releases capture on disconnection or loss of access, after **600 ms** without a reply,
or if no input reaches the other system in the first **second** after crossing. After that first
input, you can leave the pointer still while the other computer continues to answer. Should Burrow
itself stop responding on the sending computer, the capture is released after a **second**.

Releasing input keeps the pairing. To stop sharing altogether, hold the toolbar power button
for **0.8 seconds** until the ring fills. You can also focus the button and hold Space or Enter.
Releasing early cancels. Hold again to restart discovery and reconnect to the saved desk.
