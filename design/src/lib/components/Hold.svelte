<script lang="ts">
	// A button that acts only after it has been held down, for actions that are hard to take back.
	// It holds with the pointer, or with Space or Enter from the keyboard; letting go early cancels.
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';
	import { HOLD_MS } from './hold';
	import { holdCursor } from './pointer.svelte';

	interface Props extends Omit<HTMLButtonAttributes, 'children'> {
		/** Says what holding does, e.g. "Hold to stop"; read out after the button's name. */
		hint: string;
		/** Runs once the button has been held for HOLD_MS. */
		onhold: () => void;
		/** Runs when the press ends early, so the screen can say to keep holding. */
		onshort?: () => void;
		children: Snippet<[boolean]>;
	}

	let { hint, onhold, onshort, children, disabled, class: cls = '', ...rest }: Props = $props();
	const hintId = $props.id();
	let holding = $state(false);
	let timer: ReturnType<typeof setTimeout> | undefined;

	let fromKey = false;

	function start(el: Element, key = false) {
		if (disabled || holding) return;
		holding = true;
		fromKey = key;
		if (key) holdCursor.on(el);
		holdCursor.holding = true;
		timer = setTimeout(() => {
			holding = false;
			timer = undefined;
			holdCursor.hide();
			onhold();
		}, HOLD_MS);
	}
	function stop() {
		if (!holding) return;
		clearTimeout(timer);
		timer = undefined;
		holding = false;
		holdCursor.holding = false;
		if (fromKey) holdCursor.hide();
		onshort?.();
	}
	function hover(e: PointerEvent) {
		if (disabled || e.pointerType === 'touch') return holdCursor.hide();
		holdCursor.at(e.clientX, e.clientY);
	}
	const confirmKey = (e: KeyboardEvent) => e.key === ' ' || e.key === 'Enter';
</script>

<button
	type="button"
	{disabled}
	aria-describedby={hintId}
	class="touch-manipulation select-none enabled:cursor-none {cls}"
	{...rest}
	onpointerdown={(e) => {
		if (e.button !== 0) return;
		if (e.pointerType === 'touch') holdCursor.at(e.clientX, e.clientY);
		start(e.currentTarget);
	}}
	onpointermove={hover}
	onpointerenter={hover}
	onpointerup={(e) => {
		stop();
		if (e.pointerType === 'touch') holdCursor.hide();
	}}
	onpointerleave={() => {
		stop();
		holdCursor.hide();
	}}
	onpointercancel={stop}
	onkeydown={(e) => {
		if (!confirmKey(e)) return;
		e.preventDefault();
		if (!e.repeat) start(e.currentTarget, true);
	}}
	onkeyup={(e) => confirmKey(e) && stop()}
	onblur={stop}
	oncontextmenu={(e) => e.preventDefault()}
>
	{@render children(holding)}
</button>
<span id={hintId} class="sr-only">{hint}</span>
