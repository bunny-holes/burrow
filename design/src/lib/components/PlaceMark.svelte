<script lang="ts">
	import { silhouettes, type Mark } from '../placeMarks';

	let { mark, size = 20 }: { mark: Mark | null; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 16 16" fill="currentColor" class="shrink-0" aria-hidden="true" data-mark={mark ?? 'Outside'}>
	{#if mark === null}
		<path fill="none" stroke="currentColor" stroke-dasharray="2 1.5" d="M1 14.5V9A7 7 0 0 1 15 9V14.5Z" />
		<path d="M3 12L10 5H13L6 12Z" />
	{:else if typeof mark === 'number'}
		<text x="8" y="12" text-anchor="middle" class="font-mono text-[11px] font-bold">{mark}</text>
	{:else}
		<path d="{silhouettes[mark]}H10V12A2 2 0 0 0 6 12V15Z" />
	{/if}
</svg>
