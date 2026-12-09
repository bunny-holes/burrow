<script lang="ts">
	let { total, on }: { total: number; on: number } = $props();
</script>

<span class="inline-flex items-center gap-[5px]" aria-hidden="true">
	{#each Array(total) as _, i (i)}
		<span class="size-2 rounded-full border {i < on ? 'border-accent bg-accent' : 'border-hair'}"></span>
	{/each}
</span>
