import { tick } from "svelte";
import type { Desk } from "../desk.svelte";

/** How long the draft shows the moment between two networks. In the app it is as long as finding the router takes. */
export const BETWEEN_MS = 460;

/**
 * The network changes and the desk with it. This computer stays where it is; the others travel between the board and
 * their place beside it, so the person sees where each one went. The page makes a view transition of it, and with
 * reduced motion the desks change at once.
 */
class Travel {
  /** While the computers move, each carries a name that joins its card on the board to its row elsewhere. */
  on = $state(false);
  // The Outside cards can become rows below the scroll edge. Leave them in
  // the page transition so they cannot fly over the panel footer.
  #moveCards = $state(false);
  name = (id: string) => (this.#moveCards ? `computer-${id}` : undefined);
  /** Words that change in place, such as the name of the place: the old ones go before the new ones come. */
  words = (id: string) => (this.on ? `words-${id}` : undefined);

  async to(desk: Desk, network: string) {
    if (desk.between || this.on) return;
    desk.leave();
    await new Promise((r) => setTimeout(r, BETWEEN_MS));
    if (desk.between)
      await this.now(
        () => desk.arrive(network),
        !desk.outside && desk.places.some((p) => p.networks.includes(network)),
      );
  }

  /** Runs a change of place, moving the computers to where it puts them. */
  async now(change: () => void, moveCards = false) {
    // Focus follows the computer it was on, wherever its card is drawn now.
    const held = document.activeElement?.closest<HTMLElement>("[data-computer]")?.dataset.computer;
    const swap = async () => {
      change();
      // The board is drawn once it has been measured, which is one step after it appears.
      await tick();
      await tick();
    };
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (still || !document.startViewTransition) await swap();
    else {
      this.#moveCards = moveCards;
      this.on = true;
      await tick();
      await document.startViewTransition(swap).finished.catch(() => {});
      this.#moveCards = false;
      this.on = false;
    }
    if (held && document.activeElement === document.body)
      document.querySelector<HTMLElement>(`[data-computer="${held}"]`)?.focus();
  }
}

export const travel = new Travel();
