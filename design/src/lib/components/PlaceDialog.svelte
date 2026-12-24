<script lang="ts">
	import { untrack } from 'svelte';
	import { getDesk } from '../context';
	import MarkChoices from './MarkChoices.svelte';
	import type { Mark } from '../placeMarks';
	import PlaceMark from './PlaceMark.svelte';
	import Icon from './Icon.svelte';
	import { travel } from './travel.svelte';

	let { onclose }: { onclose: () => void } = $props();
	const desk = getDesk();
	const network = untrack(() => desk.network);
	let name = $state('');
	let existing = $state(false);
	let target = $state('');
	let mark = $state<Mark>(untrack(() => desk.suggestedMark));
	const taken = $derived(desk.placeNamed(name));
	const selected = $derived(desk.places.find(p => p.id === target));
	const changed = $derived(desk.between || network !== desk.network || !desk.outside);
	const disabled = $derived(changed || (existing ? !selected : !name.trim() || !!taken));

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		if (disabled) return;
		onclose();
		await travel.now(() => {
			if (network !== desk.network) return;
			if (existing) desk.joinPlace(target);
			else desk.makePlace(name, mark);
		});
		document.getElementById('place')?.focus();
	}
</script>

<dialog
	{@attach (node) => { node.showModal(); return () => node.close(); }}
	aria-labelledby="place-title"
	aria-describedby="place-detail"
	class="m-auto w-[min(480px,calc(100vw-32px))] border border-ink bg-panel p-0 text-ink cut-br-18 backdrop:bg-ink/40"
	{onclose}
	data-anchor="place-dialog"
>
	<form onsubmit={submit}>
		<div class="p-5">
			<div class="flex items-center gap-4">
				<span class="grid size-14 shrink-0 place-items-center cut-tr-11 {existing && !selected ? 'border border-dashed border-ink' : 'bg-accent text-onaccent'}">
					<PlaceMark mark={existing ? (selected?.mark ?? null) : mark} size={40} />
				</span>
				<div>
					<p class="micro">This network</p>
					<h2 id="place-title" class="font-display text-[22px] font-semibold">Make this a place?</h2>
				</div>
			</div>
			<p id="place-detail" class="mt-4 text-[15px]">Only add a network you trust. Paired computers here can share your keyboard, mouse and clipboard whenever you return.</p>
			{#if desk.places.length}
				<div role="group" aria-label="Add this network to" class="mt-5 grid grid-cols-2 border border-ink">
					{#each [false,true] as useExisting (useExisting)}
						<button type="button" aria-pressed={existing === useExisting} class="cmd -outline-offset-4! {existing === useExisting ? 'bg-plate text-onplate' : 'cmd-ghost'}" onclick={() => { existing = useExisting; if (taken) target = taken.id; }}>{useExisting ? 'Existing place' : 'New place'}</button>
					{/each}
				</div>
			{/if}
			<div class="-mx-1.5 mt-5 h-[158px] overflow-y-auto px-1.5">
				{#if existing}
					<fieldset class="grid">
						<legend class="micro mb-2">Choose a desk</legend>
						{#each desk.places as p (p.id)}
							<label class="relative flex min-h-14 cursor-pointer items-center gap-3 px-3 has-checked:bg-panel2 has-focus-visible:-outline-offset-2 has-focus-visible:outline has-focus-visible:outline-ring">
								<input type="radio" name="desk" class="sr-only" bind:group={target} value={p.id} onfocus={(e) => e.currentTarget.closest('label')?.scrollIntoView({block: 'nearest'})} />
								<PlaceMark mark={p.mark} size={28} />
								<span class="flex-1 font-display font-semibold wrap-anywhere">{p.name}</span>
								<span class="text-[13px] text-muted">{p.networks.length} {p.networks.length === 1 ? 'network' : 'networks'}</span>
								<span class="size-5">{#if target === p.id}<Icon name="check" size={20}/>{/if}</span>
							</label>
						{/each}
					</fieldset>
				{:else}
					<label class="flex flex-col gap-2">
						<span class="micro">Name</span>
						<!-- svelte-ignore a11y_autofocus -->
						<input autofocus bind:value={name} maxlength="24" autocomplete="off" placeholder="Studio" aria-invalid={!!taken} aria-describedby="place-taken" class="field border border-ink bg-panel placeholder:text-muted" data-anchor="place-name" />
					</label>
					<p id="place-taken" class="mt-1 min-h-5 text-[13px] wrap-anywhere" role="status">{taken ? `There is already a place named ${taken.name}.` : ''}</p>
					<MarkChoices bind:mark />
				{/if}
			</div>
			{#if changed}<p role="alert">The network changed. Close this window and check the place again.</p>{/if}
		</div>
		<div class="flex justify-end gap-2 border-t border-hair p-3">
			<button type="button" class="cmd cmd-ghost" onclick={onclose}>Cancel</button>
			<button type="submit" class="cmd cmd-primary cut-br-9" {disabled}>{existing ? 'Add network' : 'Make place'}</button>
		</div>
	</form>
</dialog>
