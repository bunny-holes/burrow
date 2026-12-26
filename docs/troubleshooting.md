# Troubleshooting

## The shelf is empty

Check that both computers are on the same network and sharing is on. Check **Port** in the toolbar.
Discovery starts only after Burrow can listen on a port in the [automatic range](settings.md).
If a card is visible but dimmed, choose **Restore**. If the problem persists, check the
[terminal log](diagnostics.md) for a listening or discovery error.

## The computers appear but cannot connect

Run the same build on both ends. The development protocol is `burrow/14`.
Builds with different protocol versions cannot connect. If the card returns to the shelf
with a decline message, [place it again](pairing.md) and enter the new code within two minutes.

## The pointer stays on this screen

Check that the cards share an edge and both are connected. Look for **No access** under
**In control**. Check both desks for a missing permission. On the affected Mac, open
**System Settings → Privacy & Security** and enable **Burrow** under Accessibility and
Input Monitoring. The buttons below the inspector and the **Burrow** menu open those panes.
Burrow retries every two seconds. macOS counts Input Monitoring only once Burrow starts again: choose
**Quit & Reopen** when it asks, or **Restart Burrow** on the desk.
If macOS asks again after a rebuild, or System Settings lists more than one Burrow,
install with [`cargo xtask dev`](build.md). It keeps one signed copy and says which
permissions are on. Add `--reset-permissions` to start over.
When testing between Macs, check whether Universal Control is also moving the pointer.
Linux is not supported yet.

## The clipboard works but the pointer does not cross

This happens on a Mac after you replace Burrow with a new preview. The computers connect and copied text
arrives, but the pointer stops at the edge. The [log](diagnostics.md) says `input access changed status=MissingBoth`.
macOS still holds Accessibility and Input Monitoring for the old build, even when both switches look on.

Open **System Settings → Privacy & Security → Accessibility**, select **Burrow** and remove it with **−**.
Add Burrow.app from Applications with **+** and turn it on. Do the same under **Input Monitoring**.
If macOS asks for it, quit and reopen Burrow. [Install Burrow](install.md) says why this comes back with each preview.

## The pointer stutters or jumps from a Mac on Wi-Fi

This is a known macOS issue. A Mac has one Wi-Fi radio. While AirDrop is discoverable, macOS keeps
taking that radio off your network's channel to look for nearby Apple devices, and packets wait in the
meantime. The pointer on the other computer pauses for up to about a tenth of a second, then jumps.
A jump can carry it onto the shared edge and back to the Mac. Measured from one Mac over 3,000 pings,
about 9% took 50–138 ms while AirDrop was discoverable, and none took over 21 ms with AirDrop off.

Burrow shows a notice below the inspector when a peer connection uses Wi-Fi and AirDrop is
discoverable. **Open AirDrop & Handoff** opens that pane in System Settings without changing anything.

While you use Burrow, turn AirDrop off: open **Control Center**, choose **AirDrop** and turn it off,
or set **System Settings › General › AirDrop & Handoff › AirDrop** to **No One**. Turn it on again
when you need it. A Mac connected by Ethernet is not affected.

## A trackpad gesture stays on the Mac or has no effect

Start on a Mac with the pointer already across the shared edge. Check **System Settings › Trackpad**
for the gesture and finger count. If macOS does not deliver system swipes to Burrow, they stay on the Mac.
Try pinching over content that zooms with Ctrl and the mouse wheel. On Windows a swipe acts when you
lift your fingers, a short swipe drawn back does nothing, and switching desktops needs a second
virtual desktop. If Windows refuses what Burrow puts in, the log says `the OS refused input put in
here` with the kind of input. Windows can receive gestures from a Mac but cannot send them.

## A key seems stuck or both cursors move

Use the [four left modifiers](desk.md) on the sending computer to release input.
Try the receiving computer's own keyboard or mouse. If necessary, hold the power button to stop sharing.
A Mac in the background can still show its local cursor while controlling another computer.

## Paste gives the previous text

Try a short plain-text copy and inspect `clip` in [Debug](diagnostics.md). A copy over 1 MiB
leaves the destination unchanged. Some apps mark copies as private. See [clipboard sharing](clipboard.md).
