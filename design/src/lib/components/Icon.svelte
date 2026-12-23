<script lang="ts" module>
	export type { IconName } from './icons';
</script>

<script lang="ts">
	import type { IconName } from './icons';
	// One line language for every symbol: 24-unit grid, 1.25 px square strokes, no fills except marks.
	let { name, size = 18, class: cls = '' }: { name: IconName; size?: number; class?: string } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="square" stroke-linejoin="miter" aria-hidden="true" class="shrink-0 {cls}">
	{#if name === 'layout'}
		<rect x="2.5" y="5" width="8.5" height="6" /><rect x="13" y="5" width="8.5" height="6" /><rect x="7.75" y="13" width="8.5" height="6" />
	{:else if name === 'server'}
		<rect x="3" y="4" width="18" height="12" /><path d="M9 20h6M12 16v4" />
	{:else if name === 'nearby'}
		<circle cx="12" cy="12" r="1.6" /><path d="M8.6 15.4a4.8 4.8 0 0 1 0-6.8M15.4 8.6a4.8 4.8 0 0 1 0 6.8M5.6 18.4a9 9 0 0 1 0-12.8M18.4 5.6a9 9 0 0 1 0 12.8" />
	{:else if name === 'settings'}
		<path d="M3 7h11M18 7h3M3 17h4M11 17h10" /><rect x="14" y="5" width="4" height="4" /><rect x="7" y="15" width="4" height="4" />
	{:else if name === 'log'}
		<path d="M4 6h16M4 10h16M4 14h11M4 18h7" />
	{:else if name === 'lock'}
		<rect x="5" y="10" width="14" height="10" /><path d="M8 10V7a4 4 0 0 1 8 0v3" />
	{:else if name === 'power'}
		<path d="M12 3v8" /><path d="M7.4 6.3a7.5 7.5 0 1 0 9.2 0" />
	{:else if name === 'off'}
		<circle cx="12" cy="12" r="7.5" />
	{:else if name === 'clipboard'}
		<rect x="5" y="5" width="14" height="16" /><path d="M9 3h6v4H9z" /><path d="M9 12h6M9 16h4" />
	{:else if name === 'keycap'}
		<rect x="3" y="6" width="18" height="12" /><path d="M7 10h1M11.5 10h1M16 10h1M8 14h8" />
	{:else if name === 'trash'}
		<path d="M4 6.5h16M9.5 6.5V4h5v2.5" /><path d="M6 6.5 7 20.5h10l1-14" /><path d="M10 10.5v6.5M14 10.5v6.5" />
	{:else if name === 'crosshair'}
		<circle cx="12" cy="12" r="6" /><path d="M12 2v5M12 17v5M2 12h5M17 12h5" /><circle cx="12" cy="12" r="1" fill="currentColor" stroke="none" />
	{:else if name === 'check'}
		<path d="M4.5 12.5 9.5 17.5 19.5 6.5" stroke-width="1.75" />
	{:else if name === 'close'}
		<path d="M6 6l12 12M18 6 6 18" stroke-width="1.5" />
	{:else if name === 'copy'}
		<rect x="8.5" y="8.5" width="11" height="11" /><path d="M4.5 15.5v-11h11" />
	{:else if name === 'shield'}
		<path d="M12 3 19.5 6v5.5c0 4.6-3.2 7.8-7.5 9-4.3-1.2-7.5-4.4-7.5-9V6Z" /><path d="M8.5 12l2.5 2.5 4.5-5" />
	{:else if name === 'ask'}
		<circle cx="12" cy="12" r="9" /><path d="M9.6 9.4a2.5 2.5 0 1 1 3.4 2.3c-.6.3-1 .8-1 1.5v.8" /><path d="M12 16.8v.4" stroke-width="1.75" />
	{:else if name === 'eye'}
		<path d="M2.5 12S6 6 12 6s9.5 6 9.5 6-3.5 6-9.5 6-9.5-6-9.5-6Z" /><circle cx="12" cy="12" r="2.75" />
	{:else if name === 'tag'}
		<path d="M3.5 3.5h7.5l9.5 9.5-7.5 7.5-9.5-9.5Z" /><circle cx="8" cy="8" r="1.5" />
	{:else if name === 'wall'}
		<path d="M10 3v18M14 3v18" /><path d="M10 7l4-3M10 12l4-3M10 17l4-3M10 21l4-3" />
	{:else if name === 'mac'}
		<path d="M9 9h6v6H9z M9 9V7a2 2 0 1 0-2 2h2 M15 9V7a2 2 0 1 1 2 2h-2 M15 15v2a2 2 0 1 0 2-2h-2 M9 15v2a2 2 0 1 1-2-2h2" />
	{:else if name === 'windows'}
		<rect x="4" y="4" width="7" height="7" /><rect x="13" y="4" width="7" height="7" /><rect x="4" y="13" width="7" height="7" /><rect x="13" y="13" width="7" height="7" />
	{:else if name === 'warn'}
		<path d="M12 3.5 21.5 20h-19Z" /><path d="M12 10v5" /><path d="M12 17.3v.4" stroke-width="1.75" />
	{:else if name === 'info'}
		<circle cx="12" cy="12" r="2" fill="currentColor" stroke="none" />
	{:else if name === 'link'}
		<circle cx="5.5" cy="12" r="3" /><circle cx="18.5" cy="12" r="3" /><path d="M8.5 12h7" />
	{:else if name === 'undo'}
		<path d="M5 10h10a5 5 0 0 1 0 10h-4" /><path d="M9 6 5 10l4 4" />
	{:else if name === 'arrow'}
		<path d="M4 12h15M14 7l5 5-5 5" />
	{:else if name === 'port'}
		<path d="M4 20V9h16v11M8 9V5h8v4" /><path d="M8 13v3M12 13v3M16 13v3" />
	{:else if name === 'cursor'}
		<path d="M5.5 3.5 18.5 10l-5.5 2-2 5.5Z" /><path d="M13 12l6 6" />
	{:else if name === 'pulse'}
		<path d="M2.5 12h4l2.5-6 5 12 2.5-6h5" />
	{:else if name === 'join'}
		<path d="M12 5v14M5 12h14" stroke-width="1.5" />
	{:else if name === 'place'}
		<path d="M12 21C8 16.8 5.5 13.4 5.5 10a6.5 6.5 0 0 1 13 0c0 3.4-2.5 6.8-6.5 11Z" /><circle cx="12" cy="10" r="2.25" />
	{:else if name === 'remote'}
		<rect x="3" y="4" width="18" height="12" /><path d="M9 20h6M12 16v4" /><path d="M8 10h7M12.5 7.5 15 10l-2.5 2.5" />
	{:else if name === 'remoteOff'}
		<path d="M8 4h13v12h-1M16 16H3V4h1" /><path d="M9 20h6M12 16v4" /><path d="M3.5 2.5l17 17" />
	{:else if name === 'tunnel'}
		<path d="M3 19v-6a9 9 0 0 1 18 0v6" /><path d="M8 19v-6a4 4 0 0 1 8 0v6" />
	{:else if name === 'pencil'}
		<path d="M4 20l1-4.5L16 4.5 19.5 8 8.5 19Z" /><path d="M13.5 7l3.5 3.5" />
	{:else if name === 'down'}
		<path d="M6.5 9.5 12 15l5.5-5.5" stroke-width="1.5" />
	{/if}
</svg>
