import type { IconName } from "./icons";

export interface Note {
  icon: IconName;
  /** What the popup shows: a few short pieces, such as a cell and a name. */
  parts: string[];
  /** The same thing as a sentence, for screen readers. */
  say: string;
}

/**
 * The popup that answers what the user just did. It floats over the window for a moment and goes; nothing moves to
 * make room for it, and it cannot be pressed. News from outside (a computer found nearby, connected or disconnected)
 * is NoticeCard.svelte.
 * The last note stays in place while it fades, so the popup does not change size on the way out.
 */
class Toast {
  note = $state<Note>({ icon: "info", parts: [], say: "" });
  shown = $state(false);
  #timer: ReturnType<typeof setTimeout> | undefined;

  show(note: Note, ms = 2600) {
    this.note = note;
    this.shown = true;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => (this.shown = false), ms);
  }
}

export const toast = new Toast();
