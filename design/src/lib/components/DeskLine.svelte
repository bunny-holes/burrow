<script lang="ts">
	// The middle row of the real layout, drawn as a signal line: one ring per computer.
	import { getDesk } from '../context';
	import { COLS } from '../desk.svelte';

	const desk = getDesk();
	// Static pages have no ResizeObserver. Use their view box until a measurement exists.
	let { staticWidth = 0 }: { staticWidth?: number } = $props();
	let width = $state(0);
	const w = $derived(width || staticWidth);
	const H = 200;
	const Y = 76;
	const pad = 20;

	const row = $derived(desk.me?.row ?? 1);
	const x = (c: number) => pad + ((w - 2 * pad) * (c + 0.5)) / COLS;
	const lift = (c: number) => (w < 560 && c % 2 ? 18 : 0);
	const nodes = $derived(
		Array.from({ length: COLS }, (_, c) => ({ c, m: desk.at(c, row), wait: !!desk.spot && desk.newcomers.length > 0 && desk.spot.row === row && desk.spot.col === c }))
	);
	const ticks = $derived(Array.from({ length: Math.max(0, Math.floor(w / 12)) }, (_, i) => i * 12 + 6));
	const live = (n: { m?: { status: string } }) => !!n.m && n.m.status !== 'offline';
</script>

<div class="relative h-[200px]" bind:clientWidth={width} data-anchor="deskline">
	{#if w}
		<svg class="absolute inset-0 overflow-visible" viewBox="0 0 {w} {H}" width={width || "100%"} height={H} aria-hidden="true">
			{#each ticks as t (t)}<line x1={t} x2={t} y1={Y - 3} y2={Y} class="stroke-faint" />{/each}
			<line x1="0" x2={w} y1={Y} y2={Y} class="stroke-hair" />
			{#each nodes.slice(0, -1) as n (n.c)}
				{#if live(n) && live(nodes[n.c + 1])}
					<line x1={x(n.c)} x2={x(n.c + 1)} y1={Y} y2={Y} class="stroke-accent stroke-[1.5]" />
				{/if}
			{/each}
			{#each nodes as n (n.c)}
				{@const cx = x(n.c)}
				{@const bottom = H - 30 - lift(n.c)}
				<line x1={cx} x2={cx} y1={Y} y2={bottom} class="stroke-hair" />
				<line x1={cx - (w - 2 * pad) / COLS / 3} x2={cx - (w - 2 * pad) / COLS / 3} y1={Y + 18} y2={H - 44} class="stroke-faint" />
				<circle {cx} cy={bottom} r="2" class="fill-ink" />
				{#if n.m?.status === 'this'}
					<circle {cx} cy={Y} r="34" class="fill-none stroke-hair" />
					<circle {cx} cy={Y} r="20" class="fill-ground stroke-ink stroke-3" />
					<circle {cx} cy={Y} r="5" class="fill-accent" />
				{:else if n.m?.status === 'connected'}
					<circle {cx} cy={Y} r="15" class="fill-ground stroke-ink" />
					<circle {cx} cy={Y} r="4" class="fill-ink" />
				{:else if n.m}
					<circle {cx} cy={Y} r="12" class="fill-ground stroke-hair" stroke-dasharray="3 3" />
				{:else if n.wait}
					<circle {cx} cy={Y} r="14" class="origin-center fill-none stroke-accent [transform-box:fill-box] motion-safe:animate-sweep" />
					<circle {cx} cy={Y} r="6" class="fill-ground stroke-accent" />
				{:else}
					<circle {cx} cy={Y} r="4" class="fill-ground stroke-hair" />
				{/if}
				<text x={cx} y={H - 8 - lift(n.c)} text-anchor="middle" class="font-mono text-[11.5px] tracking-[.1em] {n.m ? 'fill-ink' : 'fill-muted'}">
					{n.m ? n.m.name : n.wait ? desk.newcomers[0].machine.name + '?' : String.fromCharCode(65 + n.c)}
				</text>
			{/each}
		</svg>
	{/if}
</div>
