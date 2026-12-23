# Share the clipboard

While sharing is on, copying text or a picture on macOS or Windows sends it to **every connected
computer paired with this one**. The pointer can stay on the original screen. To test it, copy a
short line of plain text or take a screenshot to the clipboard on one computer, and paste on the other.

| What you copy | What the others get |
| --- | --- |
| Text | The plain text, up to 1 MiB (1,048,576 UTF-8 bytes) |
| A picture: a screenshot, or an image copied in a browser or editor | The picture as PNG, up to 32 MiB and 40 million pixels |
| Both, such as spreadsheet cells | The text |
| Files | Nothing |

For a larger copy, the other computers receive a size notice and keep their previous clipboard
contents. Copy a smaller selection and try again.

The mouse and keyboard go ahead of a picture on its way. If you copy something else before a picture
has arrived, only the newer copy arrives.

Burrow skips copies marked concealed or transient on macOS and checks the clipboard monitoring
and history exclusion markers on Windows. An app can copy something sensitive without those markers.
Before copying anything you want to keep local, **stop sharing** with the [power button](desk.md).
The clipboard switch in [Settings](settings.md) is still disabled.

Open [Debug](diagnostics.md) and look for `clip` to check the last source and size.
A transfer marked `too big` did not replace the clipboard.
