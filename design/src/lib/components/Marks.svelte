<script lang="ts">
	// Crosshair marks in the square corners of a panel. The panel needs `relative`.
	type Corner = 'tl' | 'tr' | 'br' | 'bl';
	let { at = ['tl', 'tr', 'br', 'bl'] }: { at?: Corner[] } = $props();
	const place: Record<Corner, string> = {
		tl: 'top-[6px] left-[6px]',
		tr: 'top-[6px] right-[6px]',
		br: 'right-[6px] bottom-[6px]',
		bl: 'bottom-[6px] left-[6px]',
	};
</script>

{#each at as c (c)}
	<span class="cross pointer-events-none absolute {place[c]}" aria-hidden="true"></span>
{/each}
