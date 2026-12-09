<script lang="ts">
	import Icon from './Icon.svelte';
	import { toast } from './notice.svelte';
</script>

<div
	class="pointer-events-none absolute bottom-14 left-1/2 z-50 -translate-x-1/2 transition-[opacity,translate] duration-200 {toast.shown ? 'opacity-100' : 'invisible translate-y-2 opacity-0'}"
	role="status"
	data-toast
>
	<div class="flex items-center gap-3 border border-plate bg-plate py-2 pr-5 pl-2 text-onplate shadow-[0_10px_24px_rgb(0_0_0/0.25)] cut-br-9" aria-hidden="true">
		<span class="grid size-8 place-items-center bg-accent text-onaccent"><Icon name={toast.note.icon} size={18} /></span>
		{#each toast.note.parts as part, i (i)}
			{#if i}<span class="h-4 w-px bg-onplate/30"></span>{/if}
			<span class="font-mono text-[14px] whitespace-nowrap">{part}</span>
		{/each}
	</div>
	<span class="sr-only">{toast.shown ? toast.note.say : ''}</span>
</div>
