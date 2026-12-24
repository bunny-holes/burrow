<script lang="ts">
	import { tick } from 'svelte';
	import Icon from './Icon.svelte';
	import MarkChoices from './MarkChoices.svelte';
	import type { Mark } from '../placeMarks';
	import PlaceMark from './PlaceMark.svelte';
	import PlaceDialog from './PlaceDialog.svelte';
	import Tip from './Tip.svelte';
	import { getDesk } from '../context';
	import type { Place } from '../desk.svelte';
	import { travel } from './travel.svelte';
	import { asker } from './ask.svelte';

	const desk = getDesk();
	const label = $derived(desk.between ? 'New network' : (desk.here?.name ?? 'Outside'));
	const mark = $derived(desk.between ? null : (desk.here?.mark ?? null));
	const who = (p: Place) => desk.computersAt(p).map((m) => m.name).join(', ') || 'No other computer yet';
	let draftMark = $state<Mark>('Steps');
	let renaming = $state<Place>();
	let name = $state('');
	const taken = $derived(desk.placeNamed(name));
	const invalid = $derived(!name.trim() ? 'Enter a name.' : taken && taken !== renaming ? 'This name is already in use.' : '');
	let menu: HTMLDivElement;
	let trigger: HTMLButtonElement;
	let expanded = $state(false);
	let naming = $state(false);

	async function rename(p: Place) {
		name = p.name;
		draftMark = p.mark;
		renaming = p;
		await tick();
		menu.querySelector<HTMLInputElement>('input[type=text]')?.select();
	}
	async function done(p: Place, save: boolean) {
		if (save && !desk.renamePlace(p.id, name, draftMark)) return;
		renaming = undefined;
		await tick();
		menu.querySelector<HTMLElement>(`[data-pencil="${p.id}"]`)?.focus();
	}
	function key(e: KeyboardEvent, p: Place) {
		if (e.isComposing || (e.key !== 'Enter' && e.key !== 'Escape')) return;
		e.preventDefault();
		e.stopPropagation();
		void done(p, e.key === 'Enter');
	}
	async function remove(p: Place) {
		menu.hidePopover();
		trigger.focus();
		if (await asker.ask({
			icon: 'trash', title: 'Delete this place?',
			detail: `Delete “${p.name}”, its desk and its saved networks? The computers stay paired.${p === desk.here ? ' Sharing here will stop.' : ''}`, yes: 'Delete place'
		})) desk.forgetPlace(p.id);
	}
	function connect() {
		menu.hidePopover();
		trigger.focus();
		naming = true;
	}
</script>

<button
	bind:this={trigger}
	type="button"
	id="place"
	popovertarget="places"
	aria-haspopup="dialog"
	aria-label="Place: {label}"
	aria-describedby="place-help"
	class="group relative flex h-11 w-[196px] cursor-pointer items-center gap-3 pr-2 text-left [anchor-name:--place] hover:bg-panel2"
	data-anchor="place"
>
	<span style:view-transition-name={travel.on ? 'place-mark' : undefined} class="grid size-11 shrink-0 place-items-center cut-tr-9 {desk.between ? 'hatch' : mark ? 'bg-accent text-onaccent' : 'border border-dashed border-ink'}">
		{#if !desk.between}
			<PlaceMark {mark} size={32} />
		{/if}
	</span>
	<span style:view-transition-name={travel.words('place')} style:view-transition-class="words" class="grid flex-1 gap-0.5">
		<span class="micro tracking-[.08em]">{desk.between ? 'Checking' : mark ? 'Place · Auto' : 'Sharing off'}</span>
		<span class="truncate font-display leading-tight font-semibold {desk.between ? 'text-[15px]' : 'text-[18px]'}">{label}</span>
	</span>
	<svg width="16" height="4" viewBox="0 0 16 4" class="shrink-0 fill-current" aria-hidden="true"><path d="M0 0h4v4H0zM6 0h4v4H6zM12 0h4v4h-4z"/></svg>
	{#if !expanded}<Tip text="Manage places · {label}" at="top" />{/if}
</button>
<span id="place-help" class="sr-only">Manage places. The network sets the place automatically. {mark ? `Mark: ${mark}.` : 'Sharing is off.'}</span>

<div
	bind:this={menu}
	id="places"
	popover="auto"
	role="dialog"
	aria-label="Places"
	class="inset-auto m-0 my-1.5 w-[min(388px,calc(100vw-24px))] border border-ink bg-panel p-0 text-ink cut-br-14 [position-anchor:--place] [position-area:block-end_span-inline-end] [position-try-fallbacks:flip-block,flip-inline,flip-block_flip-inline] open:flex open:flex-col"
	ontoggle={(e) => {
		expanded = e.newState === 'open';
		if (!expanded) renaming = undefined;
		else menu.querySelector<HTMLElement>('h2')?.focus({preventScroll:true});
	}}
	data-anchor="places"
>
	<header class="border-b border-hair p-4">
		<h2 tabindex="-1" class="font-display text-[20px] leading-tight font-semibold outline-none!">Places</h2>
		<p class="mt-1 text-[14px] text-muted">The desk follows this computer’s network.</p>
		{#if desk.between}
			<p role="status">Checking the network. Sharing is off.</p>
		{:else if desk.here}
			<div class="mt-3 flex items-center justify-between gap-2">
				<span class="text-[14px] font-medium">Wrong place?</span>
				<button type="button" class="cmd cmd-line" onclick={() => {desk.forgetNetwork(); menu.hidePopover(); trigger.focus();}}>Forget this network</button>
			</div>
		{:else}
			<button type="button" class="cmd cmd-line mt-3 w-full" onclick={connect}>Add this network to a place…</button>
		{/if}
	</header>
	<ul class="grid gap-1 overflow-y-auto p-2">
		{#each desk.places as p (p.id)}
			{@const here = desk.here === p && !desk.between}
			<li class="flex min-h-[84px] items-center gap-3 py-2 pr-1 pl-2 {here ? 'bg-panel2' : ''}" aria-current={here ? 'location' : undefined}>
				{#if renaming === p}
					<button type="button" class="cmd cmd-line size-11 shrink-0 px-0 [anchor-name:--edit-mark]" aria-label="Change mark, {draftMark}" popovertarget="edit-mark">
						<PlaceMark mark={draftMark} size={28} />
					</button>
					<div id="edit-mark" popover="auto" role="dialog" aria-label="Choose mark" class="inset-auto m-0 my-1 w-[292px] border border-ink bg-panel px-3 pb-3 text-ink cut-br-9 [position-anchor:--edit-mark] [position-area:block-end_span-inline-end] [position-try-fallbacks:flip-block,flip-inline]">
						<MarkChoices bind:mark={draftMark} current={p.mark} />
					</div>
					<div class="flex-1" role="group" aria-label="Rename place">
						<div class="flex items-center gap-1">
							<input type="text" onkeydown={(e) => key(e, p)} bind:value={name} aria-label="Name of this place" aria-invalid={!!invalid} aria-describedby="rename-error" maxlength="24" autocomplete="off" class="field border border-ink bg-panel" />
							<button type="button" class="cmd cmd-line size-9 shrink-0 px-0" aria-label="Save name and mark" disabled={!!invalid} onclick={() => done(p,true)}><Icon name="check" /></button>
							<button type="button" class="cmd cmd-ghost size-9 shrink-0 px-0" aria-label="Cancel rename" onclick={() => done(p,false)}><Icon name="close" /></button>
						</div>
						<p role="status" id="rename-error" class="mt-1 h-5 text-[13px]">{invalid || 'Choose the mark to change it.'}</p>
					</div>
				{:else}
					<span class="grid size-11 shrink-0 place-items-center cut-tr-9 {here ? 'bg-accent text-onaccent' : 'border border-hair'}">
						<PlaceMark mark={p.mark} size={32} />
					</span>
					<div class="flex-1">
						<p class="micro tracking-[.06em]">{here ? 'Here · ' : ''}{p.networks.length} {p.networks.length === 1 ? 'network' : 'networks'}</p>
						<p class="my-0.5 font-display text-[17px] leading-tight font-semibold wrap-anywhere">{p.name}<span class="sr-only">, mark {p.mark}</span></p>
						<p class="truncate text-[13px] text-muted" title={who(p)}>{who(p)}</p>
					</div>
					<div class="flex shrink-0">
						<button type="button" aria-label="Rename {p.name}" class="group relative cmd cmd-ghost size-9 px-0" onclick={() => rename(p)} data-pencil={p.id}>
							<Icon name="pencil" size={16} /><Tip text="Rename" at="left" />
						</button>
						<button type="button" aria-label="Delete {p.name}" disabled={desk.between} class="group relative cmd cmd-ghost size-9 px-0" onclick={() => remove(p)}>
							<Icon name="trash" size={16} /><Tip text="Delete place" at="left" />
						</button>
					</div>
				{/if}
			</li>
		{:else}
			<li class="p-2 text-[14px] text-muted">No saved places.</li>
		{/each}
	</ul>
</div>

{#if naming}<PlaceDialog onclose={() => (naming = false)} />{/if}

<style>
	#places {
		max-height: min(520px, 100% - 24px);
		position-try-order: most-height;
	}
</style>
