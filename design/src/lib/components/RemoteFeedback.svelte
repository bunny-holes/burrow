<script lang="ts">
	import { getDesk } from '../context';

	const desk = getDesk();
	// Windows takes a moment to turn Remote Desktop on. The button that asked for it then opens it, so only a screen reader
	// is told.
	let turnedOn = $state('');
	$effect(() => {
		if (!desk.turningOnId) return;
		turnedOn = '';
		const t = setTimeout(() => {
			const m = desk.remoteTurnedOn();
			if (m) turnedOn = `Remote Desktop to ${m.name} is on.`;
		}, 1800);
		return () => clearTimeout(t);
	});
</script>

<span class="sr-only" role="status">{turnedOn}</span>
