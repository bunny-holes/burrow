/**
 * The pointer over a hold button turns into a ring that fills while the button is held. One ring for the whole app,
 * placed where the pointer is (or on the button, when it is held from the keyboard).
 */
class HoldCursor {
  x = $state(0);
  y = $state(0);
  show = $state(false);
  holding = $state(false);

  at(x: number, y: number) {
    this.x = x;
    this.y = y;
    this.show = true;
  }

  /** The middle of an element, for holds that come from the keyboard. */
  on(el: Element) {
    const r = el.getBoundingClientRect();
    this.at(r.left + r.width / 2, r.top + r.height / 2);
  }

  hide() {
    this.show = false;
    this.holding = false;
  }
}

export const holdCursor = new HoldCursor();
