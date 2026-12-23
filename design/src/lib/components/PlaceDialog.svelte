<script lang="ts">
	// What this network is: one more network of a place there is already, or a new place with a name. A modal dialog as the
	// ask dialog is, with the focus in the name: Enter makes the place, Escape or Cancel leaves everything as it is.
	import Icon from './Icon.svelte';
	import { getDesk } from '../context';
	import type { Place } from '../desk.svelte';

	let { open = $bindable(false), onmade, onjoined }: { open?: boolean; onmade: (name: string) => void; onjoined: (id: string) => void } = $props();
	const desk = getDesk();
	let dlg = $state<HTMLDialogElement>();
	let name = $state('');
	const taken = $derived(desk.placeNamed(name));
	const who = (p: Place) => desk.computersAt(p).map((m) => m.name).join(', ') || 'No other computer yet';

	$effect(() => {
		if (!dlg) return;
		if (open && !dlg.open) {
			name = '';
			dlg.showModal();
		} else if (!open && dlg.open) dlg.close();
	});

	function submit(e: SubmitEvent) {
		e.preventDefault();
		if (!name.trim() || taken) return;
		open = false;
		onmade(name.trim());
	}
	function join(p: Place) {
		open = false;
		onjoined(p.id);
	}
</script>

<dialog
	bind:this={dlg}
	aria-labelledby="place-title"
	class="m-auto w-[min(440px,calc(100vw-32px))] border border-ink bg-panel p-0 text-ink shadow-[0_24px_48px_rgb(0_0_0/0.35)] cut-br-18 backdrop:bg-black/55"
	onclose={() => (open = false)}
	data-anchor="place-dialog"
>
	{#if open}
		<form onsubmit={submit}>
			<div class="flex items-start gap-4 p-5">
				<span class="grid size-12 shrink-0 place-items-center bg-accent text-onaccent"><Icon name="place" size={24} /></span>
				<div class="min-w-0 flex-1 pt-0.5">
					<h2 id="place-title" class="font-display text-[20px] leading-tight font-semibold">Make this a place?</h2>
					<p class="mt-1.5 text-[14px] text-muted">A place has a desk of its own, which opens whenever this computer is on its network. Computers here can then find this one.</p>
					<label class="mt-4 flex flex-col gap-1.5">
						<span class="micro">Name of a new place</span>
						<!-- svelte-ignore a11y_autofocus -->
						<input autofocus bind:value={name} maxlength="24" autocomplete="off" placeholder="Studio" aria-describedby="place-taken" class="field border border-ink bg-panel placeholder:text-muted" data-anchor="place-name" />
					</label>
					<!-- Its line is kept while empty, so a name that is taken moves nothing. -->
					<p id="place-taken" class="mt-1.5 h-5 text-[13px] {taken ? '' : 'invisible'}" role="status">{taken ? `There is already a place named ${taken.name}. Choose it below.` : ''}</p>
					{#if desk.places.length}
						<!-- A second router at home is still home: the place then has one more network, and its desk opens. -->
						<h3 class="micro mt-2" id="place-known">Or one you have</h3>
						<ul class="mt-1.5 grid max-h-[172px] gap-1.5 overflow-y-auto" aria-labelledby="place-known">
							{#each desk.places as p (p.id)}
								<li>
									<button type="button" class="grid w-full cursor-pointer border border-hair px-3 py-2 text-left -outline-offset-2! hover:border-ink hover:bg-panel2" onclick={() => join(p)}>
										<span class="truncate text-[15px] leading-tight font-semibold">This is {p.name}</span>
										<span class="mt-0.5 truncate font-mono text-[11.5px] text-muted">{who(p)}</span>
									</button>
								</li>
							{/each}
						</ul>
					{/if}
				</div>
			</div>
			<div class="flex justify-end gap-2 border-t border-hair p-3">
				<button type="button" class="cmd cmd-ghost gap-2" onclick={() => (open = false)}><Icon name="close" size={16} />Cancel</button>
				<button type="submit" class="cmd cmd-primary gap-2 cut-br-9" disabled={!name.trim() || !!taken}><Icon name="place" size={16} />Make place</button>
			</div>
		</form>
	{/if}
</dialog>
