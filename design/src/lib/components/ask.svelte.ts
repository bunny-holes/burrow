import type { IconName } from "./icons";

export interface Question {
  icon: IconName;
  title: string;
  detail?: string;
  /** The word on the button that goes ahead, such as "Remove". */
  yes: string;
}

/** The app's one confirmation dialog, for actions that are risky. ask() resolves true when the user goes ahead. */
class Asker {
  question = $state<Question | null>(null);
  #answer: ((yes: boolean) => void) | undefined;

  ask(q: Question): Promise<boolean> {
    this.#answer?.(false);
    this.question = q;
    return new Promise((resolve) => (this.#answer = resolve));
  }

  answer(yes: boolean) {
    const done = this.#answer;
    this.#answer = undefined;
    this.question = null;
    done?.(yes);
  }
}

export const asker = new Asker();
