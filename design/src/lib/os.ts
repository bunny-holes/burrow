import type { IconName } from "./components/icons";

/** The glyph for an operating system: the command key for macOS, four panes for Windows. */
export const osIcon = (os: string): IconName => (os.startsWith("mac") ? "mac" : "windows");
