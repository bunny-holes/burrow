<script lang="ts">
	// What can be done with a computer from a distance: open its screen while it is linked, or turn it on while it does
	// not answer. Both take one place, and a computer that takes neither leaves the place empty, so nothing moves.
	import Icon from './Icon.svelte';
	import Tip from './Tip.svelte';
	import { getDesk } from '../context';
	import { toast } from './notice.svelte';

	let { id, look = 'icon', at = 'top', strong = false }: { id: string; look?: 'small' | 'icon' | 'line' | 'hero'; at?: 'top' | 'left'; strong?: boolean } = $props();
	const desk = getDesk();
	const far = $derived(desk.far(id));
	const name = $derived((desk.machines.find((m) => m.id === id) ?? far?.machine)?.name ?? '');
	const waker = $derived(desk.waker(id));
	const waking = $derived(desk.wakingId === id);
	// Without a way there, whether it is off can't be known, so there is nothing to offer.
	const silent = $derived(far ? far.reach === 'silent' : desk.running && desk.asleep.includes(id));
	const show = $derived(desk.canRemote(id) ? 'remote' : waking ? 'waking' : silent ? 'wake' : 'none');
	const open = $derived(desk.remoteId === id);
	const through = $derived(waker && waker.id !== desk.meId ? `Turn on through ${waker.name}` : 'Turn on');

	const words = $derived(look === 'line' || look === 'hero');
	const box = { small: 'size-7 px-0', icon: 'size-10 px-0', line: 'h-11 w-full px-0', hero: 'h-12 w-full text-[16px]' };
	const size = { small: 16, icon: 20, line: 20, hero: 22 };

	function remote() {
		if (!open) desk.openRemote(id);
		else document.querySelector<HTMLElement>('[data-anchor=remote-screen]')?.focus();
	}
	function wake() {
		if (desk.wake(id) || waking) return;
		const where = far?.place.name ?? 'this place';
		toast.show({ icon: 'wake', parts: [name, `nobody at ${where}`], say: `No computer at ${where} is on to turn ${name} on.` });
	}
</script>

<div class="stack {words ? 'w-full' : ''}" data-action={show}>
	<button
		type="button"
		aria-label="Remote Desktop to {name}"
		aria-pressed={open}
		inert={show !== 'remote'}
		class="group relative cmd gap-2 {box[look]} {strong ? 'cmd-primary' : 'cmd-line'} {open && !strong ? 'bg-plate text-onplate hover:bg-(--plate-hover)!' : ''} {show === 'remote' ? '' : 'invisible'}"
		onclick={remote}
	>
		<Icon name="remote" size={size[look]} />{#if !words}<Tip text="Remote Desktop" {at} />{:else}<span>{look === 'hero' ? 'Open Remote Desktop' : 'Remote Desktop'}</span>{/if}
	</button>
	<button
		type="button"
		aria-label={waking ? `Turning on ${name}` : `Turn on ${name}`}
		aria-disabled={waking || !waker}
		inert={show !== 'wake' && show !== 'waking'}
		class="group relative cmd gap-2 {box[look]} cmd-line {waker || waking ? '' : 'opacity-45'} {show === 'wake' || show === 'waking' ? '' : 'invisible'}"
		onclick={wake}
	>
		<Icon name="wake" size={size[look]} class={waking ? 'text-accent-text motion-safe:animate-pulse' : ''} />{#if !words}<Tip text={waking ? 'Turning on' : waker ? through : 'Nobody there to turn it on'} {at} />{:else}<span>{waking ? 'Turning on' : 'Turn on'}</span>{/if}
	</button>
</div>
