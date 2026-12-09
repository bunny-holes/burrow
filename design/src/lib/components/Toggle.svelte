<script lang="ts">
	let { checked = $bindable(false), label, disabled = false }: { checked?: boolean; label: string; disabled?: boolean } = $props();
</script>

<button
	type="button"
	role="switch"
	aria-checked={checked}
	aria-label={label}
	{disabled}
	onclick={() => (checked = !checked)}
	class="relative inline-flex h-[22px] w-[42px] shrink-0 cursor-pointer items-center border transition-colors disabled:cursor-default disabled:opacity-40 {checked ? 'border-ink bg-accent hover:enabled:bg-(--accent-hover)' : 'border-hair bg-panel hover:enabled:border-ink hover:enabled:bg-panel2'}"
>
	<span class="absolute h-3 w-3 transition-transform {checked ? 'translate-x-[25px] bg-onaccent' : 'translate-x-[4px] border border-hair'}"></span>
</button>
