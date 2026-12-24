<script lang="ts">
	// A stand-in for the other computer's screen: a desktop with two windows and a taskbar in this language's lines. It is
	// a picture of no real system; the app draws what the other computer sends.
	let { name, class: cls = '' }: { name: string; class?: string } = $props();
	const rows = [420, 360, 480, 300, 440, 390, 330, 460];
	const code = [260, 420, 380, 180, 470, 340, 240, 410, 300];
</script>

<svg viewBox="0 0 1920 1080" role="img" aria-label="Sample picture of the screen of {name}" class={cls}>
	<rect width="1920" height="1080" class="fill-panel2" />
	{#each [150, 270, 390, 510] as r (r)}<circle cx="1480" cy="420" {r} class="fill-none stroke-hair opacity-45" stroke-width="2" />{/each}
	{#each [0, 1, 2, 3] as i (i)}
		<rect x="60" y={60 + i * 150} width="68" height="68" class="fill-panel stroke-ink" stroke-width="2" />
		<rect x="50" y={142 + i * 150} width="88" height="12" class="fill-hair" />
	{/each}

	<g>
		<path d="M250 120H1190L1220 150V800H250Z" class="fill-panel stroke-ink" stroke-width="2.5" />
		<path d="M250 180H1220M490 180V800" class="stroke-hair" stroke-width="2" />
		<rect x="280" y="143" width="190" height="16" class="fill-ink" />
		{#each [0, 1, 2, 3, 4] as i (i)}<rect x="280" y={220 + i * 54} width={[150, 120, 170, 110, 140][i]} height="14" class={i === 1 ? 'fill-ink' : 'fill-hair'} />{/each}
		{#each rows as w, i (i)}
			<rect x="530" y={218 + i * 70} width="34" height="34" class="fill-none stroke-ink" stroke-width="2" />
			<rect x="590" y={228 + i * 70} width={w} height="14" class="fill-hair" />
			<path d="M530 {272 + i * 70}H1190" class="stroke-faint" stroke-width="2" />
		{/each}
	</g>

	<g>
		<path d="M980 380H1720L1750 410V940H980Z" class="fill-panel stroke-ink" stroke-width="2.5" />
		<path d="M980 440H1750" class="stroke-hair" stroke-width="2" />
		<rect x="1010" y="403" width="150" height="16" class="fill-ink" />
		{#each code as w, i (i)}
			<rect x="1010" y={480 + i * 48} width="26" height="14" class="fill-faint" />
			<rect x={1060 + (i % 3) * 44} y={480 + i * 48} width={w} height="14" class={i === 4 ? 'fill-ink' : 'fill-hair'} />
		{/each}
	</g>

	<rect y="1016" width="1920" height="64" class="fill-panel" />
	<path d="M0 1016H1920" class="stroke-ink" stroke-width="2.5" />
	{#each [0, 1, 2, 3, 4] as i (i)}<rect x={810 + i * 62} y="1031" width="34" height="34" class={i === 1 ? 'fill-ink' : 'fill-none stroke-ink'} stroke-width="2" />{/each}
	<rect x="1770" y="1036" width="110" height="10" class="fill-hair" />
	<rect x="1800" y="1054" width="80" height="10" class="fill-hair" />
</svg>
