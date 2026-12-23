/**
 * Dragging a small window of its own by its header, kept inside the page. In the app these are windows of the system;
 * in the draft they float in the top layer.
 */
export class Floating {
  el = $state<HTMLElement>();
  #pos = $state<{ x: number; y: number } | null>(null);
  #grab: { dx: number; dy: number } | null = null;

  /** Where it was dragged to, or undefined while it is where its classes put it. */
  style = $derived(
    this.#pos
      ? `left:${this.#pos.x}px;top:${this.#pos.y}px;right:auto;bottom:auto;margin:0`
      : undefined,
  );

  down = (e: PointerEvent) => {
    if (!this.el || e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
    const r = this.el.getBoundingClientRect();
    this.#grab = { dx: e.clientX - r.left, dy: e.clientY - r.top };
    try {
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    } catch {
      // A synthetic pointer cannot be captured; the drag still works.
    }
  };
  move = (e: PointerEvent) => {
    if (!this.#grab || !this.el) return;
    const r = this.el.getBoundingClientRect();
    this.#pos = {
      x: Math.max(0, Math.min(e.clientX - this.#grab.dx, innerWidth - r.width)),
      y: Math.max(0, Math.min(e.clientY - this.#grab.dy, innerHeight - r.height)),
    };
  };
  up = () => (this.#grab = null);
}
