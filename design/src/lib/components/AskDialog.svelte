<script lang="ts">
	// A modal dialog in the browser's top layer: it covers the window without moving anything, closes with Escape,
	// and puts focus on Cancel first, so the safe answer is the easy one.
	import Icon from './Icon.svelte';
	import { asker } from './ask.svelte';

	let dlg = $state<HTMLDialogElement>();
	$effect(() => {
		if (!dlg) return;
		if (asker.question && !dlg.open) dlg.showModal();
		else if (!asker.question && dlg.open) dlg.close();
	});
</script>

<dialog
	bind:this={dlg}
	aria-labelledby="ask-title"
	class="m-auto w-[min(400px,calc(100vw-32px))] border border-ink bg-panel p-0 text-ink shadow-[0_24px_48px_rgb(0_0_0/0.35)] cut-br-18 backdrop:bg-black/55"
	onclose={() => asker.question && asker.answer(false)}
>
	{#if asker.question}
		{@const q = asker.question}
		<div class="flex items-start gap-4 p-5">
			<span class="grid size-12 shrink-0 place-items-center bg-accent text-onaccent"><Icon name={q.icon} size={24} /></span>
			<div class="min-w-0 pt-0.5">
				<h2 id="ask-title" class="font-display text-[20px] leading-tight font-semibold">{q.title}</h2>
				{#if q.detail}<p class="mt-1.5 text-[14px] wrap-anywhere text-muted">{q.detail}</p>{/if}
			</div>
		</div>
		<div class="flex justify-end gap-2 border-t border-hair p-3">
			<button type="button" class="cmd cmd-ghost gap-2" onclick={() => asker.answer(false)}><Icon name="close" size={16} />Cancel</button>
			<button type="button" class="cmd cmd-primary gap-2 cut-br-9" onclick={() => asker.answer(true)}><Icon name={q.icon} size={16} />{q.yes}</button>
		</div>
	{/if}
</dialog>
