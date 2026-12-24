<script lang="ts">
	import Icon from './Icon.svelte';
	import Ring from './Ring.svelte';
	import { getDesk } from '../context';
	import { Floating } from './floating.svelte';

	// A small window for looking under the hood. In the app it is its own little always-on-top window; here it floats in the top layer, so nothing moves.
	let { open = $bindable(false) }: { open?: boolean } = $props();
	const desk = getDesk();
	// The header is the handle, as in the app: drag it to put the window anywhere.
	const win = new Floating();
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
		const el = win.el;
		if (!el) return;
		const shown = el.matches(':popover-open');
		if (open && !shown) el.showPopover();
		if (!open && shown) el.hidePopover();
	});

	const peers = $derived([
		...desk.machines.filter((m) => m.status !== 'this').map((m) => ({ id: m.id, name: m.name, live: desk.isLinked(m.id) })),
		...desk.elsewhere.filter((f) => !desk.onDesk(f.machine.id)).map((f) => ({ id: f.machine.id, name: f.machine.name, live: f.reach === 'linked' })),
	]);
	const W = 96;
	const H = 20;
	// The top of each line is 10 ms, or its own slowest: a computer reached over Tailscale is always above that.
	const line = (s: number[]) => {
		const top = Math.max(10, ...s);
		return s.map((v, i) => `${((i / 39) * W).toFixed(1)},${(H - (v / top) * H).toFixed(1)}`).join(' ');
	};
	const facts = $derived([
		['tls', '1.3 · X25519MLKEM768'],
		['port', `${desk.port}${desk.portAuto ? ' auto' : ''}`],
		['mdns', '_burrow._tcp'],
		// The layout every computer agreed on at the handshake, and whose hands are on the controls.
		['rev', '14 · same on all'],
		['ctl', desk.running ? (desk.lead?.name ?? '—') : '—'],
		['clip', 'studio-mac · 12 KB'],
		// Which network this is, and the way to the computers that are not on it.
		...(desk.hasPlaces ? [['place', desk.between ? '—' : (desk.here?.name ?? 'not a place')], ['ts', { on: desk.me?.tail ?? '—', off: 'off', none: 'not installed' }[desk.tailscale]]] : []),
	]);
</script>

<div bind:this={win.el} popover="manual" role="dialog" aria-label="Debug" style={win.style} class="fixed inset-auto right-6 bottom-6 m-0 w-[320px] border border-ink bg-panel p-0 text-ink shadow-[0_12px_24px_rgb(0_0_0/0.18)] cut-tr-14">
	<div class="flex h-9 cursor-grab touch-none items-center gap-2 border-b border-hair pr-1 pl-3 transition-colors select-none hover:bg-panel2 active:cursor-grabbing" onpointerdown={win.down} onpointermove={win.move} onpointerup={win.up} onpointercancel={win.up} data-anchor="debug-handle">
		<Icon name="pulse" size={16} />
		<span class="micro text-ink">Debug</span>
		<button type="button" aria-label="Close debug window" class="ml-auto grid size-7 place-items-center text-muted hover:text-ink" onclick={() => (open = false)}><Icon name="close" size={16} /></button>
	</div>
	<ul class="grid gap-2 p-3">
		{#each peers as m (m.id)}
			{@const lat = m.live ? desk.latency(m.id) : null}
			{@const s = desk.samples[m.id] ?? []}
			<li class="grid grid-cols-[20px_minmax(0,1fr)_96px_5ch] items-center gap-2.5">
				<Ring kind={m.live ? 'live' : 'offline'} size={16} />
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
