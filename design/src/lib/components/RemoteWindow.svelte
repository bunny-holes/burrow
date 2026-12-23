<script lang="ts">
	// Another computer's screen, in a window of its own so that the desk stays free beside it. In the app it is a window of
	// the system; here it floats in the top layer. Everything of ours sits in the title strip, as tall as the desk window's:
	// nothing lies over the other screen, and closing the window is what closes the session.
	import Icon from './Icon.svelte';
	import Tip from './Tip.svelte';
	import SampleScreen from './SampleScreen.svelte';
	import { getDesk } from '../context';
	import { osIcon } from '../os';
	import { Floating } from './floating.svelte';

	const desk = getDesk();
	const win = new Floating();
	const id = $derived(desk.remoteId ?? '');
	const far = $derived(desk.far(id));
	const machine = $derived(desk.machines.find((m) => m.id === id) ?? far?.machine);
	const linked = $derived(desk.isLinked(id));
	const latency = $derived(linked ? desk.latency(id) : null);
	const way = $derived(!linked ? 'Not reachable' : `${far ? `${far.place.name} · Tailscale` : 'Nearby'}${latency === null ? '' : ` · ${latency} ms`}`);
	let fit = $state(true);
	let sent = $state(false);
	let opener: HTMLElement | null = null;

	$effect(() => {
		const el = win.el;
		if (!el) return;
		const shown = el.matches(':popover-open');
		if (desk.remoteId && !shown) {
			opener = document.activeElement as HTMLElement | null;
			fit = true;
			el.showPopover();
			el.querySelector<HTMLElement>('[data-anchor=remote-screen]')?.focus({ preventScroll: true });
		} else if (!desk.remoteId && shown) {
			el.hidePopover();
			opener?.focus({ preventScroll: true });
		}
	});

	// The system keeps these three keys for itself, on both computers, so a button sends them.
	function sendKeys() {
		sent = true;
		setTimeout(() => (sent = false), 1400);
	}
</script>

<div
	bind:this={win.el}
	popover="manual"
	role="dialog"
	aria-label="Remote Desktop to {machine?.name ?? ''}"
	style={win.style}
	class="fixed inset-0 m-auto h-fit w-[min(1120px,calc(100vw-32px))] border border-ink bg-panel p-0 text-ink shadow-[0_24px_48px_rgb(0_0_0/0.35)] cut-tr-24"
	data-anchor="remote"
>
	{#if machine}
		<!-- svelte-ignore a11y_no_static_element_interactions -->
		<div class="flex h-10 cursor-grab touch-none items-center gap-4 border-b border-hair pr-9 pl-5 select-none active:cursor-grabbing" onpointerdown={win.down} onpointermove={win.move} onpointerup={win.up} onpointercancel={win.up} data-anchor="remote-strip">
			<!-- The window's own keys, drawn as the desk window's; only Close does something in the draft. -->
			<span class="flex shrink-0 items-center gap-2">
				<button type="button" aria-label="Close Remote Desktop" class="group relative -m-1.5 grid size-[26px] cursor-pointer place-items-center" onclick={() => (desk.remoteId = null)}>
					<svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><circle cx="7" cy="7" r="6" class="fill-none stroke-ink group-hover:fill-accent" /><circle cx="7" cy="7" r="2.5" class="fill-accent group-hover:fill-onaccent" /></svg>
					<Tip text="Close · its programs keep running" at="right" />
				</button>
				{#each [1, 2] as i (i)}<svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><circle cx="7" cy="7" r="6" class="fill-none stroke-ink" /></svg>{/each}
			</span>
			<h2 class="flex items-center gap-2 font-display text-[17px] leading-none font-semibold"><Icon name={osIcon(machine.os)} size={16} />{machine.name}</h2>
			<p class="truncate font-mono text-[12px] tabular-nums {linked ? 'text-muted' : 'text-accent-text'}">{way}</p>

			<div class="ml-auto flex shrink-0 items-center gap-3">
				<div role="radiogroup" aria-label="Size of the screen" class="flex border border-ink">
					{#each [[true, 'Fit', 'Fit the window'], [false, '1:1', 'Actual size']] as const as [value, label, name] (label)}
						<button type="button" role="radio" aria-checked={fit === value} aria-label={name} class="group relative h-[26px] w-11 cursor-pointer font-mono text-[12px] tracking-[.06em] {fit === value ? 'bg-plate text-onplate hover:bg-(--plate-hover)' : 'text-muted hover:bg-panel2 hover:text-ink'}" onclick={() => (fit = value)}>{label}<Tip text={name} /></button>
					{/each}
				</div>
				<button type="button" aria-label="Send Ctrl+Alt+Del" class="group relative cmd cmd-line h-7 px-3 font-mono text-[12px] font-medium" disabled={!linked} onclick={sendKeys}>
					<span class="stack place-items-center"><span class={sent ? 'invisible' : ''}>Ctrl+Alt+Del</span><span class={sent ? '' : 'invisible'}>Sent</span></span>
					<Tip text="Send Ctrl+Alt+Del" />
				</button>
			</div>
			<span class="sr-only" role="status">{sent ? `Sent Ctrl+Alt+Del to ${machine.name}.` : linked ? '' : `${machine.name} can't be reached.`}</span>
		</div>

		<!-- Fitted, the whole screen shows; at 1:1 this box scrolls over it. Its own size never changes. -->
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div role="group" tabindex="0" aria-label="Screen of {machine.name}" class="aspect-video w-full bg-ground outline-offset-[-3px]! {fit ? 'overflow-hidden' : 'overflow-auto'} {linked ? '' : 'opacity-40'}" data-anchor="remote-screen">
			<SampleScreen name={machine.name} class={fit ? 'block size-full' : 'block h-[1080px] w-[1920px] max-w-none'} />
		</div>
	{/if}
</div>
