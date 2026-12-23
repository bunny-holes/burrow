Burrow for Linux (x86_64)

Run ./burrow in this folder from an X11 or Wayland desktop with Vulkan
and glibc 2.35 or later. Use the same preview on both computers.
On Linux, you can open the window, find nearby computers and pair them. Keyboard, mouse and clipboard sharing are not available yet.

If the window stays black on X11 without a graphics driver, use a Wayland
session or a system with Mesa 24.0 or later.

For a launcher, put burrow on your desktop session's PATH and install
the .desktop file and icon from this folder with these commands.

  install -Dm755 burrow ~/.local/bin/burrow
  install -Dm644 *.desktop -t ~/.local/share/applications
  install -Dm644 *.svg -t ~/.local/share/icons/hicolor/scalable/apps

Make sure ~/.local/bin is on your PATH before using the launcher.
Libraries and first steps are at https://burrow.xiyo.dev/docs/install/

Copyright 2026 Burrow Devs. GPL-3.0-or-later. See LICENSE.
Source: https://github.com/bunny-holes/burrow
