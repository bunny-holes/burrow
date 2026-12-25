<script lang="ts">
	// Remote Desktop to a computer: open its screen, or turn it on there first when it is off. One button for both, so the
	// focus stays on it while it changes. Where neither can be done its place is kept and empty, and the inspector says why.
	import Icon from './Icon.svelte';
	import Tip from './Tip.svelte';
	import { getDesk } from '../context';
	import { asker } from './ask.svelte';

	let { id, look = 'icon', at = 'top', strong = false }: { id: string; look?: 'icon' | 'line' | 'hero' | 'tray'; at?: 'top' | 'left'; strong?: boolean } = $props();
	const desk = getDesk();
	const name = $derived((desk.machines.find((m) => m.id === id) ?? desk.far(id)?.machine)?.name ?? '');
	const state = $derived(desk.remote(id));
	const open = $derived(desk.remoteId === id);
	const words = $derived(state === 'off' ? 'Turn on Remote Desktop' : state === 'turningOn' ? 'Turning on…' : 'Open Remote Desktop');
	const label = $derived(state === 'turningOn' ? `Turning on… Remote Desktop to ${name}` : `${words} to ${name}`);
	const shown = $derived(state === 'on' || state === 'off' || state === 'turningOn');

	const box = { tray: 'h-9 px-2.5 text-[13px]', icon: 'size-10 px-0', line: 'h-11 w-full px-0', hero: 'h-12 w-full text-[16px]' };
	const size = { tray: 16, icon: 20, line: 20, hero: 22 };

	async function press() {
		if (open) document.querySelector<HTMLElement>('[data-anchor=remote-screen]')?.focus();
		else if (state === 'on') desk.openRemote(id);
		else if (state === 'off') {
			// It opens that computer to its whole network, not only to this one, so it is asked first.
			const yes = await asker.ask({
				icon: 'power',
				title: `Turn on Remote Desktop to ${name}?`,
				detail: `Any device on its network can then try to sign in to ${name}, with an account of ${name} that has a password. Turn it off again in Windows Settings there.`,
				yes: 'Turn on',
			});
			if (yes) desk.turnOnRemote(id);
		}
	}
</script>

<button
	type="button"
	aria-label={label}
	aria-pressed={state === 'on' ? open : undefined}
	aria-disabled={state === 'turningOn' || undefined}
	inert={!shown}
	class="group relative cmd gap-2 {box[look]} {strong ? 'cmd-primary' : 'cmd-line'} {open && !strong ? 'bg-plate text-onplate hover:bg-(--plate-hover)!' : ''} {state === 'turningOn' ? 'cursor-default opacity-45' : ''} {shown ? '' : 'invisible'}"
	onclick={press}
	data-remote={state}
>
	<Icon name={state === 'on' ? 'remote' : 'remoteOff'} size={size[look]} />{#if look === 'icon'}<Tip text={words} {at} />{:else}<span>{look === 'tray' && state === 'on' ? 'Remote Desktop' : words}</span>{/if}
</button>
