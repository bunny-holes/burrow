# Share clipboard text

While sharing is on, copying text on macOS or Windows sends it to **every connected computer
paired with this one**. The pointer can stay on the original screen. To test it, copy a short
line of plain text on one computer and paste into a text editor on the other.

The current limit is 1 MiB (1,048,576 UTF-8 bytes). For a larger copy, the other computers
receive a size notice and keep their previous clipboard contents. Copy a shorter selection and
try again. Images and files are outside the text clipboard feature.

Burrow skips text marked concealed or transient on macOS and checks the clipboard monitoring
and history exclusion markers on Windows. An app can copy sensitive text without those markers.
Before copying text you want to keep local, **stop sharing** with the [power button](desk.md).
The clipboard switch in [Settings](settings.md) is still disabled.

Open [Debug](diagnostics.md) and look for `clip` to check the last source and size.
A transfer marked `too big` did not replace the clipboard.
