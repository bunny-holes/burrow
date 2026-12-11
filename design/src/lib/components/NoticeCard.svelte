<script lang="ts">
	import { tick } from 'svelte';
	import Icon, { type IconName } from './Icon.svelte';
	import Ring, { type RingKind } from './Ring.svelte';
	import { getDesk } from '../context';
	import type { Notice, NoticeKind } from '../desk.svelte';

	// News from outside, said inside the window: a computer found nearby, connected, disconnected, a clipboard too big
	// to share, or a pairing ended on the other computer. Nothing else.
	// The toast answers what you just did and cannot be pressed; this one can, and takes you to the computer it is
	// about. It floats at the top right of the panel, so nothing moves for it, and it goes by itself. While the window
	// is not active (another app in front, minimised, in the tray), the app uses the OS notification instead.
	const MS = 4000;
	const desk = getDesk();
	const kinds: Record<NoticeKind, { ring: RingKind; icon?: IconName; label: string; go: string; say: string; arrow: boolean }> = {
		found: { ring: 'new', label: 'found nearby · on the shelf', go: 'found nearby. Show the shelf', say: 'found nearby. It waits on the shelf below the board.', arrow: true },
		connected: { ring: 'live', label: 'connected', go: 'connected. Show it on the desk', say: 'connected.', arrow: false },
		disconnected: { ring: 'offline', label: 'disconnected', go: 'disconnected. Show it on the desk', say: 'disconnected.', arrow: false },
		clipboardTooBig: { ring: 'live', icon: 'clipboard', label: 'clipboard too big to share', go: 'copied something too big to share. Show it on the desk', say: 'copied something too big to share. Pasting here gives the last thing that came over.', arrow: false },
		pairingEnded: { ring: 'offline', label: 'ended the pairing · on the shelf', go: 'ended the pairing. Show the shelf', say: 'ended the pairing, so it is off the desk here too. It waits on the shelf below the board.', arrow: true },
	};

	// The last notice stays while it fades out, so its box keeps its size and its words.
	let last = $state<Notice>({ kind: 'found', id: '', name: '' });
	const n = $derived(desk.notice ?? last);
	const k = $derived(kinds[n.kind]);
	const shown = $derived(desk.notice !== null);
	// It does not go away under the pointer or the keyboard focus.
	let held = $state(false);

	$effect(() => {
		const now = desk.notice;
		if (!now) return;
		last = { ...now };
		if (held) return;
		const t = setTimeout(() => (desk.notice = null), MS);
		return () => clearTimeout(t);
	});

	// A found computer, and one that ended the pairing, waits on the shelf; one that connected or dropped off is selected
	// on the board.
	async function open() {
		const { kind, id } = n;
		const shelf = kind === 'found' || kind === 'pairingEnded';
		desk.notice = null;
		held = false;
		desk.tab = 'layout';
		if (!shelf) desk.select(id);
		await tick();
		const to = document.querySelector<HTMLElement>(shelf ? '[data-anchor=tray]' : `[data-anchor="card-${id}"]`);
		if (!to) return;
		to.focus({ preventScroll: true });
		to.scrollIntoView({ block: 'nearest', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
	}
</script>

<div class="pointer-events-none absolute top-4 right-6 z-40 max-w-[calc(100%-3rem)]" data-notice>
	<button
		type="button"
		aria-label="{n.name} {k.go}"
		inert={!shown}
		data-kind={n.kind}
		class="pointer-events-auto flex h-16 w-[340px] max-w-full cursor-pointer items-center gap-3 border border-plate bg-plate pr-4 pl-2.5 text-left text-onplate shadow-[0_10px_24px_rgb(0_0_0/0.25)] transition-[opacity,translate,visibility] duration-180 cut-br-9 hover:border-(--plate-hover) hover:bg-(--plate-hover) {shown ? '' : 'invisible translate-x-3 opacity-0'}"
		onclick={open}
		onpointerenter={() => (held = true)}
		onpointerleave={() => (held = false)}
		onfocusin={() => (held = true)}
		onfocusout={() => (held = false)}
	>
		<span class="grid size-10 shrink-0 place-items-center bg-accent text-onaccent">{#if k.icon}<Icon name={k.icon} size={22} />{:else}<Ring kind={k.ring} size={22} tone="stroke-onaccent" />{/if}</span>
		<span class="flex min-w-0 flex-col gap-0.5" aria-hidden="true">
			<span class="truncate font-display text-[17px] leading-tight font-semibold">{n.name}</span>
			<span class="micro truncate text-onplate/70">{k.label}</span>
		</span>
		<Icon name="arrow" size={18} class="ml-auto -rotate-90 {k.arrow ? '' : 'invisible'}" />
	</button>
	<p class="sr-only" role="status" aria-live="polite">{shown ? `${n.name} ${k.say}` : ''}</p>
</div>
