# Troubleshooting

## The shelf is empty

Check that both computers are on the same network and sharing is on. Check **Port** in the toolbar.
Discovery starts only after Burrow can listen on a port in the [automatic range](settings.md).
If a card is visible but dimmed, choose **Restore**. If the problem persists, check the
[terminal log](diagnostics.md) for a listening or discovery error.

## The computers appear but cannot connect

Update both computers together. This build uses `burrow/6` and advertises `v=6` nearby.
Builds with different protocol versions cannot connect. If the card returns to the shelf
with a decline message, [place it again](pairing.md) and enter the new code within two minutes.

## The pointer stays on this screen

Check that the cards share an edge and both are connected. Look for **No access** under
**In control**. On macOS, grant Accessibility and Input Monitoring to **Burrow**. Burrow retries
every two seconds. If macOS asks again after a rebuild, check the [signing identity](build.md).
When testing between Macs, check whether Universal Control is also moving the pointer.
Linux input sharing is unavailable.

## A trackpad gesture stays on the Mac or has no effect

Start on a Mac with the pointer already across the shared edge. Check **System Settings › Trackpad**
for the gesture and finger count. If macOS does not deliver system swipes to Burrow, they stay on the Mac.
Try pinching over content that supports zoom. On Windows, enable touch gestures and try an app
that handles touch. Windows can receive gestures from a Mac but cannot send them.

## A key seems stuck or both cursors move

Use the [four left modifiers](desk.md) on the sending computer to release input.
Try the receiving computer's own keyboard or mouse. If necessary, hold the power button to stop sharing.
A Mac in the background can still show its local cursor while controlling another computer.

## Paste gives the previous text

Try a short plain-text copy and inspect `clip` in [Debug](diagnostics.md). A copy over 1 MiB
leaves the destination unchanged. Some apps mark copies as private. See [clipboard sharing](clipboard.md).
