<script lang="ts">
	// The ring that replaces the pointer over a hold button: empty while hovering, full after HOLD_MS (800 ms) held.
	import { holdCursor as c } from './pointer.svelte';
</script>

<div
	class="pointer-events-none fixed top-0 left-0 z-[100] -mt-6 -ml-6 translate-x-(--cx) translate-y-(--cy) {c.show ? '' : 'invisible'}"
	style:--cx="{c.x}px"
	style:--cy="{c.y}px"
	aria-hidden="true"
>
	<svg width="48" height="48" viewBox="0 0 48 48" class="-rotate-90">
		<circle cx="24" cy="24" r="19" class="fill-panel/70 stroke-ink stroke-[1.5]" />
		<circle
			cx="24"
			cy="24"
			r="19"
			pathLength="100"
			class="fill-none stroke-accent stroke-[4] [stroke-dasharray:100_101] {c.holding ? 'transition-[stroke-dashoffset] duration-[800ms] ease-linear [stroke-dashoffset:0]' : 'opacity-0 transition-[stroke-dashoffset,opacity] duration-150 ease-out [stroke-dashoffset:101]'}"
		/>
		<circle cx="24" cy="24" r="2.5" class="fill-ink" />
	</svg>
</div>
