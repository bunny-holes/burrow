<script lang="ts">
	// A computer that placed this one asks to be placed too. Its user is at that computer, which shows a code: typing it
	// here proves the two are the computers they say, and the code itself never crosses the network. A modal dialog in
	// the browser's top layer, as the ask dialog is. The focus starts in the code, the sixth digit sends it, and Escape
	// or Decline says no.
	import Icon from './Icon.svelte';
	import { getDesk } from '../context';
	import { PAIRING_TRIES } from '../desk.svelte';

	const desk = getDesk();
	let dlg = $state<HTMLDialogElement>();
	let typed = $state('');
	const ask = $derived(desk.pairing);
	const left = $derived(PAIRING_TRIES - (ask?.wrong ?? 0));

	$effect(() => {
		if (!dlg) return;
		if (ask && !dlg.open) {
			typed = '';
			dlg.showModal();
		} else if (!ask && dlg.open) dlg.close();
	});

	// Only digits count, in two groups of three as the other computer shows them.
	function input(e: Event & { currentTarget: HTMLInputElement }) {
		const digits = e.currentTarget.value.replace(/\D/g, '').slice(0, 6);
		typed = digits.length > 3 ? `${digits.slice(0, 3)} ${digits.slice(3)}` : digits;
		e.currentTarget.value = typed;
		if (digits.length === 6) {
			desk.enterCode(digits);
			typed = '';
			e.currentTarget.value = '';
		}
	}
</script>

<dialog
	bind:this={dlg}
	aria-labelledby="pairing-title"
	class="m-auto w-[min(400px,calc(100vw-32px))] border border-ink bg-panel p-0 text-ink shadow-[0_24px_48px_rgb(0_0_0/0.35)] cut-br-18 backdrop:bg-black/55"
	onclose={() => desk.pairing && desk.declinePairing()}
	data-anchor="pairing"
>
	{#if ask}
		<div class="flex items-start gap-4 p-5">
			<span class="grid size-12 shrink-0 place-items-center bg-accent text-onaccent"><Icon name="link" size={24} /></span>
			<div class="min-w-0 flex-1 pt-0.5">
				<h2 id="pairing-title" class="font-display text-[20px] leading-tight font-semibold">{ask.name} wants to share this keyboard and mouse</h2>
				<p class="mt-1.5 text-[14px] text-muted">Type the code {ask.name} shows.</p>
				<!-- svelte-ignore a11y_autofocus -->
				<input
					autofocus
					aria-label="Pairing code"
					autocomplete="one-time-code"
					inputmode="numeric"
					maxlength="7"
					placeholder="000 000"
					value={typed}
					oninput={input}
					class="mt-4 h-12 w-full border border-ink bg-panel px-3 font-mono text-[24px] tabular-nums tracking-[0.2em] text-ink placeholder:text-muted focus-visible:outline-accent"
					data-anchor="pairing-code"
				/>
				<!-- Its line is kept while empty, so a wrong code moves nothing. -->
				<p class="mt-2 h-5 text-[13px] {ask.wrong ? '' : 'invisible'}" role="status" data-anchor="pairing-status">
					{ask.wrong ? `Wrong code. ${left} ${left === 1 ? 'try' : 'tries'} left.` : ''}
				</p>
			</div>
		</div>
		<div class="flex justify-end gap-2 border-t border-hair p-3">
			<button type="button" class="cmd cmd-ghost gap-2" onclick={() => desk.declinePairing()} data-anchor="pairing-decline"><Icon name="close" size={16} />Decline</button>
		</div>
	{/if}
</dialog>
