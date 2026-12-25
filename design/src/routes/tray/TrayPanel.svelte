<script lang="ts">
	import Icon from '../../lib/components/Icon.svelte';
	import Ring from '../../lib/components/Ring.svelte';
	import PlaceMark from '../../lib/components/PlaceMark.svelte';
	import Toggle from '../../lib/components/Toggle.svelte';
	import RemoteAction from '../../lib/components/RemoteAction.svelte';
	import { reachText, remoteNote } from '../../lib/components/reach';
	import { getDesk } from '../../lib/context';
	import type { Machine, Far } from '../../lib/desk.svelte';
	import type { Tray } from './tray.svelte';

	let { tray, openDesk, add, review }: { tray: Tray; openDesk: () => void; add: () => void; review: () => void } = $props();
	const desk = getDesk();
	const local = $derived(desk.machines.filter(m => m.id !== desk.meId && !desk.far(m.id)));
	const groups = $derived([...desk.places, undefined].map(place => ({place, rows: desk.elsewhere.filter(f => f.place?.id === place?.id)})).filter(g => g.rows.length));
</script>

{#snippet computer(m: Machine, far?: Far)}
	{@const live = desk.isLinked(m.id)}
	{@const state = desk.remote(m.id)}
	{@const away = tray.pointer?.id === m.id}
	<li class="flex min-h-[54px] items-center gap-2.5 px-5 py-1.5">
		{#if away}<Icon name="cursor" class="text-accent-text" size={20} />
		{:else}<Ring kind={live ? 'live' : 'offline'} size={20} class={live ? '' : 'text-muted'} />{/if}
		<div class="flex-1">
			<p class="truncate font-display text-[17px] leading-tight font-semibold" title={m.name}>{m.name}</p>
			<p class="mt-0.5 font-mono text-[12px] leading-4 text-muted">{far ? reachText(desk, far) : live ? `Nearby · ${desk.latency(m.id) ?? '—'} ms` : 'Offline'}</p>
			{#if state === 'heldOff' || state === 'noHost'}<p class="text-[13px] text-muted">{remoteNote(desk,m)}</p>{/if}
		</div>
		{#if state === 'on' || state === 'off' || state === 'turningOn'}
			<RemoteAction id={m.id} look="tray" />
		{/if}
	</li>
{/snippet}

<header class="flex shrink-0 items-center gap-3 border-b border-hair px-5 py-4">
	<span class="grid size-11 shrink-0 place-items-center cut-tr-9 {desk.between ? 'hatch' : desk.here ? 'bg-accent text-onaccent' : 'border border-dashed border-ink'}">
		{#if !desk.between}<PlaceMark mark={desk.here?.mark ?? null} size={32} />{/if}
	</span>
	<div class="flex-1">
		<p class="micro">{desk.between ? 'Checking' : desk.outside ? 'Sharing off' : 'Place · Auto'}</p>
		<h2 class="truncate font-display text-[23px] leading-tight font-semibold" title={tray.name}>{desk.between ? 'Network' : tray.name}</h2>
	</div>
	<span class="text-[14px] font-medium">Sharing {desk.outside ? '' : desk.sharing ? 'on' : 'off'}</span>
	<Toggle label="Sharing" disabled={!tray.canShare} bind:checked={() => desk.sharing, (v) => tray.setSharing(v)} />
</header>
{#if tray.issue}
	<div role="status" class="flex items-start gap-3 border-b border-hair bg-panel2 px-5 py-4">
		<Icon name="warn" size={22} class="text-accent-text" />
		<div><p class="font-semibold">{tray.issue[0]}</p><p class="mt-1 text-[14px] leading-snug">{tray.issue[1]}</p></div>
	</div>
{:else if !desk.running}
	<p class="p-5">Burrow is stopped. Open the desk to start it.</p>
{/if}
{#if desk.pairing}
	<div class="flex items-center gap-2 border-b border-hair bg-panel2 px-5 py-3">
		<span class="flex-1 text-[14px]"><b>{desk.pairing.name}</b> wants to pair.</span>
		<button type="button" class="cmd cmd-line" onclick={review}>Review</button>
	</div>
{/if}
{#if desk.running}
	<div class="min-h-0 overflow-y-auto overscroll-contain py-2" data-anchor="tray-computers">
		{#if !desk.paired}
			<div class="px-5 py-4">
				<h3 class="font-display text-[18px] font-semibold">Just this computer</h3>
				<p class="mt-1 text-[14px] text-muted">{desk.outside ? 'Make this network a place first. Then open the desk to pair computers nearby.' : 'Open the desk to pair a computer from the nearby shelf.'}</p>
			</div>
		{:else}
			{#if desk.outside}
				<p class="px-5 py-2 text-[14px] text-muted">Sharing is off. Remote Desktop still works.</p>
			{:else}
				<h3 class="micro px-5 pt-2 pb-1">Here</h3>
				<ul>
					{#each local as m (m.id)}{@render computer(m)}
					{:else}<li class="px-5 py-2 text-[14px] text-muted">No other computer here.</li>{/each}
				</ul>
			{/if}
			{#each groups as g (g.place?.id ?? '')}
				<h3 class="mx-5 mt-1 flex items-center gap-2 border-t border-faint pt-3 pb-1 font-display text-[15px] font-semibold">
					<PlaceMark mark={g.place?.mark ?? null} size={18} />
					<span class="truncate">{g.place?.name ?? 'No place'}</span>
					<span class="micro ml-auto">Elsewhere</span>
				</h3>
				<ul>{#each g.rows as f (f.machine.id)}{@render computer(f.machine,f)}{/each}</ul>
			{/each}
		{/if}
	</div>
{/if}
<footer class="shrink-0 border-t border-hair bg-panel2">
	{#if tray.pointer}
		<div class="flex items-center justify-between gap-2 px-4 pt-3">
			<span class="truncate text-[14px]">On {tray.pointer.name}</span>
			<button type="button" class="cmd cmd-primary" onclick={() => { tray.pointerId = null; document.getElementById('tray-desk')?.focus(); }}><Icon name="cursor" size={16}/>Bring the pointer back</button>
		</div>
	{/if}
	<div class="flex items-center justify-between gap-2 p-3">
		<button id="tray-desk" type="button" class="cmd cmd-ghost h-10 gap-2 px-2" onclick={openDesk}><Icon name="layout" size={20} />Open Burrow</button>
		{#if desk.outside && !desk.between && desk.running}
			<button type="button" class="cmd cmd-line" onclick={add}>Make this a place</button>
		{:else if desk.running}
			<span class="mr-2 flex items-center gap-1.5 font-mono text-[12px] text-muted"><Icon name="link" size={16}/>{desk.linked}/{desk.paired} linked</span>
		{/if}
	</div>
</footer>
