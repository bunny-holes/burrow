<script lang="ts">
	import { marks, type Mark } from '../placeMarks';
	import { getDesk } from '../context';
	import PlaceMark from './PlaceMark.svelte';

	let { mark = $bindable(), current }: { mark: Mark; current?: Mark } = $props();
	const desk = getDesk();
	const available = $derived(marks.filter(m => m === current || !desk.places.some(p => p.mark === m)));
	const choices = $derived(typeof current === 'number' ? [current, ...available] : available.length ? available : [desk.suggestedMark]);
</script>

<fieldset class="mt-2">
	<legend class="micro mb-2">Mark · {mark}</legend>
	<div class="flex flex-wrap gap-y-3 pt-1 pb-2 {choices.length >= 10 ? 'justify-between gap-x-1' : 'gap-x-2'}">
		{#each choices as m (m)}
			<label class="relative grid {choices.length > 10 ? 'size-8' : 'size-9'} cursor-pointer place-items-center border border-hair hover:bg-panel2 has-checked:border-ink has-checked:bg-accent has-checked:text-onaccent has-focus-visible:outline has-focus-visible:outline-offset-2 has-focus-visible:outline-ring">
				<input type="radio" name="mark" aria-label={String(m)} class="sr-only" bind:group={mark} value={m} />
				<PlaceMark mark={m} size={24} />
				{#if mark === m}<span class="absolute -bottom-1.5 h-0.5 w-5 bg-ink"></span>{/if}
			</label>
		{/each}
	</div>
</fieldset>
