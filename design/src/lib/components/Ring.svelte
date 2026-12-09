<script lang="ts" module>
	export type RingKind = 'this' | 'live' | 'offline' | 'new' | 'empty';
</script>

<script lang="ts">
	// The state of a computer, as the rings on the desk line: this one (thick, orange core), live (dot), offline (dashed),
	// new (sweeping orange), empty spot (small hollow). Learn the five and every screen reads at a glance.
	// tone colours the orange strokes of the new ring, for one that sits on orange (stroke-onaccent).
	let { kind, size = 22, tone = 'stroke-accent', class: cls = '' }: { kind: RingKind; size?: number; tone?: string; class?: string } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true" class="shrink-0 overflow-visible {cls}">
	{#if kind === 'this'}
		<circle cx="12" cy="12" r="9" class="fill-none stroke-current stroke-[2.5]" /><circle cx="12" cy="12" r="3" class="fill-accent" />
	{:else if kind === 'live'}
		<circle cx="12" cy="12" r="8" class="fill-none stroke-current" /><circle cx="12" cy="12" r="2.5" class="fill-current" />
	{:else if kind === 'offline'}
		<circle cx="12" cy="12" r="7.5" class="fill-none stroke-current opacity-60" stroke-dasharray="2.5 2.5" />
	{:else if kind === 'new'}
		<circle cx="12" cy="12" r="10" class="origin-center fill-none {tone} [transform-box:fill-box] motion-safe:animate-sweep" />
		<circle cx="12" cy="12" r="4.5" class="fill-none {tone}" />
	{:else}
		<circle cx="12" cy="12" r="3" class="fill-none stroke-current opacity-60" />
	{/if}
</svg>
