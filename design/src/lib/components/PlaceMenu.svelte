<script lang="ts">
	// Where this computer is, beside the name of the screen: it decides which desk is open and whether anything is shared,
	// so it is there on every tab. It changes by itself with the network. Pressing it lists the places, to rename or forget
	// one.
	import { tick } from 'svelte';
	import Icon from './Icon.svelte';
	import Ring from './Ring.svelte';
	import Tip from './Tip.svelte';
	import { getDesk } from '../context';
	import type { Place } from '../desk.svelte';
	import { asker } from './ask.svelte';
	import { listed } from './reach';
	import { travel } from './travel.svelte';

	const desk = getDesk();
	const label = $derived(desk.between ? 'New network' : (desk.here?.name ?? 'Outside'));
	const who = (p: Place) => desk.computersAt(p).map((m) => m.name).join(', ') || 'No other computer yet';
	let renaming = $state<string | null>(null);
	let menu = $state<HTMLDivElement>();

	async function rename(p: Place) {
		renaming = p.id;
		await tick();
		menu?.querySelector<HTMLInputElement>(`[data-rename="${p.id}"]`)?.select();
	}
	// Leaving the field keeps the name, as every field in Settings does; Escape leaves the old one.
	async function done(p: Place, name: string | null) {
		if (renaming !== p.id) return;
		if (name !== null) desk.renamePlace(p.id, name);
		renaming = null;
		await tick();
		if (document.activeElement === document.body) menu?.querySelector<HTMLElement>(`[data-pencil="${p.id}"]`)?.focus();
	}
	// The list closes for the question, so the focus goes to the button that opens it, whatever the answer.
	async function forget(p: Place) {
		const here = desk.placeId === p.id;
		const alone = desk.onlyAt(p.id).map((m) => m.name);
		const stay = alone.length
			? `${listed(alone)} ${alone.length > 1 ? 'stay' : 'stays'} paired, listed elsewhere without a place.`
			: desk.computersAt(p).length
				? 'Its computers stay paired.'
				: '';
		const yes = await asker.ask({
			icon: 'trash',
			title: `Forget ${p.name}?`,
			detail: `Its desk goes, and Burrow does not know its ${p.networks > 1 ? 'networks' : 'network'} any more${here ? ', so nothing is shared here then' : ''}. ${stay}`.trim(),
			yes: 'Forget',
		});
		if (yes && here) await travel.now(() => desk.forgetPlace(p.id));
		else if (yes) desk.forgetPlace(p.id);
		document.getElementById('place')?.focus();
	}
	function key(e: KeyboardEvent & { currentTarget: HTMLInputElement }, p: Place) {
		if (e.key !== 'Enter' && e.key !== 'Escape') return;
		e.preventDefault();
		e.stopPropagation();
		void done(p, e.key === 'Enter' ? e.currentTarget.value : null);
	}
</script>

<button
	type="button"
	id="place"
	popovertarget="places"
	aria-haspopup="dialog"
	aria-label="Place: {label}"
	class="group relative flex h-11 w-[196px] cursor-pointer items-center gap-2.5 border bg-panel px-3 text-left [anchor-name:--place] hover:bg-panel2 {desk.here && !desk.between ? 'border-ink' : 'border-dashed border-hair'}"
	data-anchor="place"
>
	<span class="stack size-5 place-items-center">
		<Icon name="place" size={20} class={desk.between ? 'invisible' : desk.here ? '' : 'text-muted'} />
		{#if desk.between}<Ring kind="new" size={18} />{/if}
	</span>
	<span style:view-transition-name={travel.words('place')} style:view-transition-class="words" class="flex-1 truncate font-display text-[17px] leading-none font-semibold {desk.here && !desk.between ? '' : 'text-muted'}">{label}</span>
	<Icon name="down" size={14} class="text-muted" />
	<Tip text="Place" />
</button>

<div
	bind:this={menu}
	id="places"
	popover="auto"
	role="dialog"
	aria-label="Places"
	class="inset-auto m-0 mt-1.5 w-[372px] border border-ink bg-panel p-0 text-ink shadow-[0_12px_24px_rgb(0_0_0/0.18)] cut-br-14 [position-anchor:--place] [position-area:block-end_span-inline-end]"
	ontoggle={(e) => e.newState === 'closed' && (renaming = null)}
	data-anchor="places"
>
	<ul class="grid gap-1 p-2">
		{#each desk.places as p (p.id)}
			{@const here = desk.placeId === p.id && !desk.between}
			<li class="grid h-14 grid-cols-[20px_minmax(0,1fr)_72px] items-center gap-3 pr-1 pl-2 {here ? 'bg-panel2' : ''}" aria-current={here ? 'location' : undefined}>
				<Ring kind={here ? 'this' : 'empty'} size={18} />
				{#if renaming === p.id}
					<input value={p.name} aria-label="Name of this place" maxlength="24" autocomplete="off" class="field border border-ink bg-panel" data-rename={p.id} onkeydown={(e) => key(e, p)} onblur={(e) => done(p, e.currentTarget.value)} />
				{:else}
					<span class="min-w-0">
						<span class="flex items-baseline gap-2"><span class="truncate font-display text-[16px] leading-tight font-semibold">{p.name}</span>{#if p.networks > 1}<span class="shrink-0 font-mono text-[11.5px] text-muted">{p.networks} networks</span>{/if}{#if here}<span class="sr-only">, this computer is here</span>{/if}</span>
						<span class="block truncate font-mono text-[11.5px] text-muted">{who(p)}</span>
					</span>
				{/if}
				<span class="flex {renaming === p.id ? 'invisible' : ''}">
					<button type="button" aria-label="Rename {p.name}" class="group relative grid size-9 cursor-pointer place-items-center text-muted hover:text-ink" onclick={() => rename(p)} data-pencil={p.id}>
						<Icon name="pencil" size={16} /><Tip text="Rename" at="left" />
					</button>
					<button type="button" aria-label="Forget {p.name}" class="group relative grid size-9 cursor-pointer place-items-center text-muted hover:text-ink" disabled={desk.between} onclick={() => forget(p)}>
						<Icon name="trash" size={16} /><Tip text="Forget" at="left" />
					</button>
				</span>
			</li>
		{:else}
			<li class="px-2 py-2 text-[14px] text-muted">No place yet.</li>
		{/each}
	</ul>
	<p class="border-t border-hair px-4 py-3 text-[13px] text-muted">The desk changes by itself with the network.</p>
</div>
