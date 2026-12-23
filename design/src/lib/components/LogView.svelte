<script lang="ts">
	import Icon from './Icon.svelte';
	import Tip from './Tip.svelte';
	import { getDesk } from '../context';

	const desk = getDesk();
	// Every computer keeps the same kind of log: it listens, finds the others, and agrees on the layout and on who is in
	// control when they connect. Nobody is the server.
	const lines = $derived.by(() => {
		const me = desk.me?.name ?? '';
		const other = desk.machines.find((m) => m.status === 'connected');
		const far = desk.elsewhere.find((f) => f.reach === 'linked');
		const out: [string, 'info' | 'warn', string][] = [
			['10:02:11', 'warn', 'port 24800 is in use by another program, trying 24801'],
			['10:02:11', 'info', 'listening on [::]:24801 and 0.0.0.0:24801'],
		];
		// A network that is not a place is only listened on: this computer is not advertised there.
		if (desk.outside) out.push(['10:02:11', 'info', 'network: the router is new, so this is not a place; nothing is shared']);
		else {
			if (desk.here) out.push(['10:02:11', 'info', `network: the router is known, opening the ${desk.here.name} desk`]);
			out.push(['10:02:11', 'info', `mdns: advertising this computer as ${me} on port 24801`]);
		}
		if (other)
			out.push(
				['10:02:12', 'info', `mdns: found ${other.name} at ${other.addr}, trusted`],
				['10:02:12', 'info', `${other.name}: connected, tls 1.3, X25519MLKEM768`],
				['10:02:12', 'info', `${other.name}: handshake, layout rev 14 on both, ${desk.lead?.name} in control`],
			);
		if (desk.places.length && desk.tailscale !== 'on') out.push(['10:02:12', 'warn', `tailscale: ${desk.tailscale === 'off' ? 'off' : 'not installed'}, computers at other places are not dialed`]);
		if (far) out.push(['10:02:13', 'info', `tailscale: ${far.machine.name} at ${far.machine.tail} connected, tls 1.3, X25519MLKEM768`]);
		if (desk.machines.some((m) => m.id === 'thinkpad')) out.push(['10:05:40', 'warn', '"thinkpad" did not answer for 30 s, marked offline']);
		if (desk.entry('air')) out.push(['10:14:03', 'info', 'mdns: found air-13 at 192.168.0.40'], ['10:14:03', 'info', 'air-13 is not in the layout, on the shelf']);
		return out;
	});
	const warns = $derived(lines.filter((l) => l[1] === 'warn').length);
	let copied = $state(false);

	async function copy() {
		try {
			await navigator.clipboard.writeText(lines.map((l) => l.join('  ')).join('\n'));
		} catch {
			// The viewer may refuse clipboard access; the icon still confirms the click.
		}
		copied = true;
		setTimeout(() => (copied = false), 1500);
	}
</script>

<div class="flex flex-col gap-6">
	<div class="border border-ink bg-panel cut-tr-16" data-anchor="log">
		<div class="flex items-center gap-5 border-b border-hair py-2 pr-2 pl-4 font-mono text-[13px]">
			<span class="flex items-center gap-1.5" title="Lines"><Icon name="log" size={16} class="text-muted" />{lines.length}<span class="sr-only">lines</span></span>
			<span class="flex items-center gap-1.5 {warns ? 'text-accent-text' : 'text-muted'}" title="Warnings"><Icon name="warn" size={16} />{warns}<span class="sr-only">warnings</span></span>
			<button type="button" aria-label={copied ? 'Copied' : 'Copy log'} class="group relative cmd cmd-line ml-auto size-9 px-0 cut-tr-9" onclick={copy} data-anchor="log-copy">
				<span class="stack place-items-center">
					<Icon name="copy" size={18} class={copied ? 'invisible' : ''} />
					<Icon name="check" size={18} class="text-accent {copied ? '' : 'invisible'}" />
				</span>
				<Tip text={copied ? 'Copied' : 'Copy log'} at="left" />
			</button>
		</div>
		<ol class="overflow-x-auto py-2 font-mono text-[13px] leading-[2]">
			{#each lines as [t, lv, msg], i (i)}
				<li class="relative flex items-center gap-4 px-4 whitespace-nowrap">
					{#if lv === 'warn'}<span class="absolute top-1.5 bottom-1.5 left-0 w-[3px] bg-accent"></span>{/if}
					<span class="text-muted">{t}</span>
					<Icon name={lv === 'warn' ? 'warn' : 'info'} size={15} class={lv === 'warn' ? 'text-accent' : 'text-hair'} />
					<span class="sr-only">{lv}</span>
					<span>{msg}</span>
				</li>
			{/each}
		</ol>
	</div>
</div>
