<script lang="ts">
	let { mac }: { mac: boolean } = $props();
</script>

<svg aria-hidden="true" width="80" height="20" viewBox="0 0 80 20" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round">
	<path d="M1 7Q9 0 17 7M4 10Q9 5 14 10M7 13Q9 11 11 13" />
	<circle cx="9" cy="15" r=".7" fill="currentColor" />
	{#if mac}
		<circle cx="36" cy="8" r="5"/><path d="M40 12l5 5" />
	{:else}
		<path d="M28 8H31L36 4V16L31 12H28ZM39 7Q42 10 39 13M42 4Q48 10 42 16" />
	{/if}
	<rect x="57" y="5" width="18" height="10" rx="2" />
	<rect x="59" y="7" width="12" height="6" fill="currentColor" stroke="none" rx="1" />
	<path d="M77 8V12" />
</svg>
