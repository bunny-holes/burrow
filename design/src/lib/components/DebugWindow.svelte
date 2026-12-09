<script lang="ts">
	import Icon from './Icon.svelte';
	import Ring from './Ring.svelte';
	import { getDesk } from '../context';

	// A small window for looking under the hood. In the app it is its own little always-on-top window; here it floats in the top layer, so nothing moves.
	let { open = $bindable(false) }: { open?: boolean } = $props();
	const desk = getDesk();
	let el: HTMLDivElement | undefined = $state();
	// The header is the handle, as in the app: drag it to put the window anywhere. Kept inside the viewport.
	let pos = $state<{ x: number; y: number } | null>(null);
	let grab: { dx: number; dy: number } | null = null;
	function down(e: PointerEvent) {
		if (!el || e.button !== 0 || (e.target as HTMLElement).closest('button')) return;
		const r = el.getBoundingClientRect();
		grab = { dx: e.clientX - r.left, dy: e.clientY - r.top };
		try {
			(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
		} catch {
			// A synthetic pointer cannot be captured; the drag still works.
		}
	}
	function drag(e: PointerEvent) {
		if (!grab || !el) return;
		const r = el.getBoundingClientRect();
		pos = {
			x: Math.min(Math.max(0, e.clientX - grab.dx), innerWidth - r.width),
			y: Math.min(Math.max(0, e.clientY - grab.dy), innerHeight - r.height),
		};
	}
	let copied = $state(false);
	async function copyFp() {
		try {
			await navigator.clipboard.writeText(desk.me?.fp ?? '');
		} catch {
			// The viewer may refuse clipboard access; the icon still confirms the click.
		}
		copied = true;
		setTimeout(() => (copied = false), 1500);
	}

	$effect(() => {
		if (!el) return;
		const shown = el.matches(':popover-open');
		if (open && !shown) el.showPopover();
		if (!open && shown) el.hidePopover();
	});

	const peers = $derived(desk.machines.filter((m) => m.status !== 'this'));
	const W = 96;
	const H = 20;
	const TOP = 10;
	const line = (s: number[]) => s.map((v, i) => `${((i / 39) * W).toFixed(1)},${(H - (Math.min(v, TOP) / TOP) * H).toFixed(1)}`).join(' ');
	const facts = $derived([
		['tls', '1.3 · X25519MLKEM768'],
		['port', `${desk.port}${desk.portAuto ? ' auto' : ''}`],
		['mdns', '_burrow._tcp'],
		// The layout every computer agreed on at the handshake, and whose hands are on the controls.
		['rev', '14 · same on all'],
		['ctl', desk.running ? (desk.lead?.name ?? '—') : '—'],
		['clip', 'studio-mac · 12 KB'],
	]);
</script>

<div bind:this={el} popover="manual" role="dialog" aria-label="Debug" style={pos ? `left:${pos.x}px;top:${pos.y}px;right:auto;bottom:auto` : undefined} class="fixed inset-auto right-6 bottom-6 m-0 w-[320px] border border-ink bg-panel p-0 text-ink shadow-[0_12px_24px_rgb(0_0_0/0.18)] cut-tr-14">
	<div class="flex h-9 cursor-grab touch-none items-center gap-2 border-b border-hair pr-1 pl-3 transition-colors select-none hover:bg-panel2 active:cursor-grabbing" onpointerdown={down} onpointermove={drag} onpointerup={() => (grab = null)} onpointercancel={() => (grab = null)} data-anchor="debug-handle">
		<Icon name="pulse" size={16} />
		<span class="micro text-ink">Debug</span>
		<button type="button" aria-label="Close debug window" class="ml-auto grid size-7 place-items-center text-muted hover:text-ink" onclick={() => (open = false)}><Icon name="close" size={16} /></button>
	</div>
	<ul class="grid gap-2 p-3">
		{#each peers as m (m.id)}
			{@const lat = desk.latency(m.id)}
			{@const s = desk.samples[m.id] ?? []}
			<li class="grid grid-cols-[20px_minmax(0,1fr)_96px_5ch] items-center gap-2.5">
				<Ring kind={desk.running && m.status === 'connected' ? 'live' : 'offline'} size={16} />
				<span class="truncate text-[13px] font-medium {lat === null ? 'text-muted' : ''}">{m.name}</span>
				<svg width={W} height={H} aria-hidden="true">
					<line x1="0" y1={H - 0.5} x2={W} y2={H - 0.5} class="stroke-faint" />
					{#if lat !== null && s.length > 1}<polyline points={line(s)} class="fill-none stroke-accent" />{/if}
				</svg>
				<span class="text-right font-mono text-[12px] tabular-nums {lat === null ? 'text-muted' : ''}">{lat === null ? '—' : `${lat} ms`}</span>
			</li>
		{/each}
	</ul>
	<dl class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1 border-t border-hair p-3 font-mono text-[12px]">
		{#each facts as [k, v] (k)}
			<dt class="text-muted">{k}</dt>
			<dd class="truncate">{v}</dd>
		{/each}
		<!-- Fingerprints matter when a computer is first trusted, and when something looks wrong; this one can be copied to compare. -->
		<dt class="self-center text-muted">fp</dt>
		<dd class="flex items-center gap-2">
			<span class="truncate">{desk.me?.fp ?? ''}</span>
			<button type="button" aria-label={copied ? 'Copied' : 'Copy fingerprint'} class="ml-auto grid size-6 place-items-center text-muted hover:text-ink" onclick={copyFp}>
				<span class="stack place-items-center">
					<Icon name="copy" size={14} class={copied ? 'invisible' : ''} />
					<Icon name="check" size={14} class="text-accent {copied ? '' : 'invisible'}" />
				</span>
			</button>
		</dd>
	</dl>
</div>
