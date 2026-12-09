<script lang="ts">
	// Switch lab: candidate on/off switches side by side, in the same line language as the app.
	type V = 'now' | 'hatch' | 'rail' | 'bars' | 'led' | 'seg';
	const variants: { id: V; code: string; name: string; idea: string }[] = [
		{ id: 'now', code: 'S-00', name: 'Current', idea: 'Track and thumb. Off looks like an empty checkbox.' },
		{ id: 'hatch', code: 'S-01', name: 'Hatched track', idea: 'Off is hatched like an offline computer on the board; on is the orange plate.' },
		{ id: 'rail', code: 'S-02', name: 'Rail and slider', idea: 'A fader on a ruled rail. The lit part of the rail is how far the slider went.' },
		{ id: 'bars', code: 'S-03', name: 'Level bars', idea: 'A readout that fills bar by bar, with the state written beside it.' },
		{ id: 'led', code: 'S-04', name: 'Lamp readout', idea: 'A lighted push button: a lamp and the word, in brackets.' },
		{ id: 'seg', code: 'S-05', name: 'Two cells', idea: 'OFF and ON both written; the live one is filled.' }
	];
	let live = $state<Record<V, boolean>>({ now: true, hatch: true, rail: true, bars: true, led: true, seg: true });
	const tick = ['left-[6px]', 'left-[16px]', 'left-[26px]', 'left-[36px]', 'left-[46px]'];
	const stagger = ['delay-0', 'delay-[45ms]', 'delay-[90ms]', 'delay-[135ms]'];
</script>

{#snippet word(on: boolean)}
	<span class="stack font-mono text-[11px] leading-none tracking-[.14em]">
		<span class={on ? '' : 'invisible'} aria-hidden={!on}>ON</span>
		<span class={on ? 'invisible' : ''} aria-hidden={on}>OFF</span>
	</span>
{/snippet}

{#snippet sw(v: V, on: boolean, disabled: boolean, flip?: () => void)}
	<button type="button" role="switch" aria-checked={on} aria-label="{v} switch" {disabled} onclick={flip}
		class="inline-flex shrink-0 cursor-pointer items-center disabled:cursor-default disabled:opacity-40">
		{#if v === 'now'}
			<span class="relative inline-flex h-[22px] w-[42px] items-center border {on ? 'border-ink bg-accent' : 'border-hair bg-panel'}">
				<span class="absolute h-3 w-3 transition-transform {on ? 'translate-x-[25px] bg-onaccent' : 'translate-x-[4px] border border-hair'}"></span>
			</span>
		{:else if v === 'hatch'}
			<span class="relative block h-[22px] w-[46px] border {on ? 'border-ink bg-accent' : 'border-muted bg-[repeating-linear-gradient(135deg,var(--color-hair)_0_1px,transparent_1px_5px)]'}">
				<span class="absolute top-[3px] size-[14px] bg-ink transition-[left] duration-150 {on ? 'left-[27px]' : 'left-[3px]'}"></span>
			</span>
		{:else if v === 'rail'}
			<span class="relative block h-[22px] w-[52px]">
				<span class="absolute inset-x-0 top-1/2 h-px bg-hair"></span>
				{#each tick as t (t)}<span class="absolute top-[7px] h-[8px] w-px bg-hair {t}"></span>{/each}
				<span class="absolute top-1/2 left-0 h-[2px] -translate-y-1/2 bg-accent transition-[width] duration-150 {on ? 'w-[40px]' : 'w-0'}"></span>
				<span class="absolute top-[2px] h-[18px] w-[12px] bg-ink transition-[left] duration-150 cut-br-4 {on ? 'left-[40px]' : 'left-0'}"></span>
			</span>
		{:else if v === 'bars'}
			<span class="inline-flex items-center gap-2 {on ? 'text-ink' : 'text-muted'}">
				<span class="flex h-[22px] gap-[3px] border p-[3px] {on ? 'border-ink' : 'border-hair'}">
					{#each [0, 1, 2, 3] as i (i)}
						<span class="w-[6px] border transition-colors {stagger[on ? i : 3 - i]} {on ? 'border-accent bg-accent' : 'border-hair'}"></span>
					{/each}
				</span>
				{@render word(on)}
			</span>
		{:else if v === 'led'}
			<span class="inline-flex h-[22px] items-center gap-2 border px-2 {on ? 'border-ink text-ink' : 'border-hair text-muted'}">
				<span class="size-2 rounded-full border {on ? 'border-accent bg-accent ring-3 ring-accent/25' : 'border-muted'}"></span>
				{@render word(on)}
			</span>
		{:else}
			<span class="grid h-[22px] w-[72px] grid-cols-2 border font-mono text-[10.5px] tracking-[.12em] {on ? 'border-ink' : 'border-hair'}">
				<span class="grid place-items-center {on ? 'text-muted' : 'bg-faint text-ink'}">OFF</span>
				<span class="grid place-items-center {on ? 'bg-accent text-onaccent' : 'text-muted'}">ON</span>
			</span>
		{/if}
	</button>
{/snippet}

<svelte:head><title>Burrow switch lab</title></svelte:head>

<main class="stock min-h-screen p-10 text-ink">
	<p class="micro"><a href="#/" class="hover:text-ink">← Burrow</a> / switch lab</p>
	<h1 class="mt-2 font-display text-[34px] leading-tight font-semibold">On and off</h1>
	<p class="mt-1 max-w-[70ch] text-[15px] text-muted">The same switch in every state. Try the last column, and the example rows under each one.</p>

	<div class="mt-8 border border-hair bg-panel">
		<div class="grid grid-cols-[260px_repeat(4,120px)_1fr] items-center border-b border-hair px-5 py-3">
			<span class="micro">Switch</span><span class="micro">Off</span><span class="micro">On</span><span class="micro">Disabled</span><span class="micro">Try it</span><span class="micro">In a settings row</span>
		</div>
		{#each variants as v (v.id)}
			<div class="grid grid-cols-[260px_repeat(4,120px)_1fr] items-center gap-y-2 border-b border-hair px-5 py-5 last:border-b-0" data-variant={v.id}>
				<div class="pr-6">
					<div class="micro">{v.code}</div>
					<div class="font-display text-[18px] font-semibold">{v.name}</div>
					<div class="text-[13px] leading-snug text-muted">{v.idea}</div>
				</div>
				<div>{@render sw(v.id, false, false)}</div>
				<div>{@render sw(v.id, true, false)}</div>
				<div class="flex gap-2">{@render sw(v.id, true, true)}</div>
				<div>{@render sw(v.id, live[v.id], false, () => (live[v.id] = !live[v.id]))}</div>
				<div class="flex max-w-[340px] items-start justify-between gap-4 border-l border-hair pl-5">
					<div>
						<div class="text-[15px] leading-snug font-medium">Share clipboard</div>
						<div class="mt-0.5 text-[13px] leading-snug text-muted">Copy here, paste there</div>
					</div>
					{@render sw(v.id, live[v.id], false, () => (live[v.id] = !live[v.id]))}
				</div>
			</div>
		{/each}
	</div>
</main>
