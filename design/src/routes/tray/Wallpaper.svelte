<!-- A sample wallpaper for the draft desktop. The shell and the panel use separate surfaces. -->
<svg viewBox="0 0 1000 700" preserveAspectRatio="xMidYMid slice" class="absolute inset-0 size-full" aria-hidden="true">
	<defs>
		<linearGradient id="paper" x2="0.85" y2="1">
			<stop stop-color="var(--plate)" />
			<stop offset="1" stop-color="var(--muted)" />
		</linearGradient>
		<linearGradient id="fold" x1="0" y1="0" x2="1" y2="0.75">
			<stop stop-color="var(--onplate)" />
			<stop offset=".24" stop-color="var(--hair)" />
			<stop offset=".46" stop-color="var(--plate)" />
			<stop offset=".63" stop-color="var(--muted)" />
			<stop offset=".8" stop-color="var(--plate)" />
			<stop offset="1" stop-color="var(--hair)" />
		</linearGradient>
		<linearGradient id="edge" x1="0" y1="0.3" x2="1" y2=".7">
			<stop stop-color="var(--accent)" />
			<stop offset=".56" stop-color="var(--plate)" />
			<stop offset="1" stop-color="var(--accent)" />
		</linearGradient>
	</defs>
	<rect width="1000" height="700" fill="url(#paper)" />
	{#each Array(16) as _, i (i)}
		<path d="M-300 520C130 620 100 112 420 110S740 360 1270 -80V980H-300Z" transform="translate({-i*9} {i*27}) rotate({i*1.8} 410 380)" fill={i === 5 ? 'url(#edge)' : 'url(#fold)'} stroke="var(--onplate)" stroke-opacity=".2" />
	{/each}
</svg>
