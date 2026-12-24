<script lang="ts">
	// Another computer's screen, in a window of its own so that the desk stays free beside it. In the app it is a window of
	// the system; here it floats in the top layer. Everything of ours sits in the title strip, as tall as the desk window's:
	// nothing lies over the other screen, and closing the window is what closes the session. Only the first time a card over
	// it says how to get the keyboard back, which is what the keys that let captured input go do everywhere.
	// Nobody is signed in when it opens: the account is that computer's, and its password is typed each time and not kept.
	import { tick, untrack } from 'svelte';
	import Icon from './Icon.svelte';
	import Tip from './Tip.svelte';
	import SampleScreen from './SampleScreen.svelte';
	import { getDesk } from '../context';
	import { osIcon } from '../os';
	import { Floating } from './floating.svelte';

	let { compact = false, onreturn }: { compact?: boolean; onreturn?: () => void } = $props();
	const desk = getDesk();
	const win = new Floating();
	const id = $derived(desk.remoteId ?? '');
	const far = $derived(desk.far(id));
	const machine = $derived(desk.machines.find((m) => m.id === id) ?? far?.machine);
	const linked = $derived(desk.isLinked(id));
	const latency = $derived(linked ? desk.latency(id) : null);
	const way = $derived(!linked ? 'Not reachable' : `${far ? [far.place?.name, 'Tailscale'].filter(Boolean).join(' · ') : 'Nearby'}${latency === null ? '' : ` · ${latency} ms`}`);
	let fit = $state(true);
	let sent = $state(false);
	let telling = $state(false);
	let stage = $state<'asking' | 'signingIn' | 'shown'>('asking');
	let user = $state('');
	let password = $state('');
	let userField = $state<HTMLInputElement>();
	let opener: HTMLElement | null = null;
	let strip = $state<HTMLDivElement>();
	let screen = $state<HTMLDivElement>();

	const RELEASE = ['ControlLeft', 'ShiftLeft', 'AltLeft', 'MetaLeft'];
	const keys = $derived(desk.me?.os.startsWith('macOS') ? ['Control', 'Shift', 'Option', 'Command'] : ['Ctrl', 'Shift', 'Alt', 'Windows']);
	const down = new Set<string>();

	$effect(() => {
		const el = win.el;
		if (!el) return;
		const shown = el.matches(':popover-open');
		if (desk.remoteId && !shown) {
			opener = document.activeElement as HTMLElement | null;
			fit = true;
			telling = false;
			stage = 'asking';
			password = '';
			el.showPopover();
			void tick().then(() => userField?.focus({ preventScroll: true }));
		} else if (!desk.remoteId && shown) {
			el.hidePopover();
			if (onreturn) void tick().then(onreturn);
			else opener?.focus({ preventScroll: true });
		}
	});

	// The password leaves its field as it is sent. The form keeps its place while that computer answers.
	function signIn(e: SubmitEvent) {
		e.preventDefault();
		if (!user.trim()) return userField?.focus();
		const asked = id;
		password = '';
		stage = 'signingIn';
		setTimeout(async () => {
			if (desk.remoteId !== asked) return;
			stage = 'shown';
			telling = !desk.remoteTold;
			desk.remoteTold = true;
			// The card is there before the focus comes, so a screen reader says it with the screen.
			await tick();
			screen?.focus({ preventScroll: true });
		}, 700);
	}

	// All four together, and the keyboard is this computer's again: the focus leaves the screen for the title strip.
	function press(e: KeyboardEvent) {
		down.add(e.code);
		if (!RELEASE.every((k) => down.has(k))) return;
		down.clear();
		telling = false;
		strip?.querySelector('button')?.focus();
	}
	function told() {
		telling = false;
		screen?.focus({ preventScroll: true });
	}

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
	class="fixed inset-0 m-auto h-fit {compact ? 'w-[min(780px,calc(100vw-96px))]' : 'w-[min(1120px,calc(100vw-32px))]'} border border-ink bg-panel p-0 text-ink shadow-[0_24px_48px_rgb(0_0_0/0.35)] cut-tr-24"
	data-anchor="remote"
>
	{#if machine}
		<!-- svelte-ignore a11y_no_static_element_interactions -->
		<div bind:this={strip} class="flex h-10 cursor-grab touch-none items-center gap-4 border-b border-hair pr-9 pl-5 select-none active:cursor-grabbing" onpointerdown={win.down} onpointermove={win.move} onpointerup={win.up} onpointercancel={win.up} data-anchor="remote-strip">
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
						<button type="button" role="radio" aria-checked={fit === value} aria-label={name} disabled={stage !== 'shown'} class="group relative h-[26px] w-11 cursor-pointer font-mono disabled:cursor-default disabled:opacity-45 text-[12px] tracking-[.06em] {fit === value ? 'bg-plate text-onplate hover:bg-(--plate-hover)' : 'text-muted hover:bg-panel2 hover:text-ink'}" onclick={() => (fit = value)}>{label}<Tip text={name} /></button>
					{/each}
				</div>
				<button type="button" aria-label="Send Ctrl+Alt+Del" class="group relative cmd cmd-line h-7 px-3 font-mono text-[12px] font-medium" disabled={!linked || stage !== 'shown'} onclick={sendKeys}>
					<span class="stack place-items-center"><span class={sent ? 'invisible' : ''}>Ctrl+Alt+Del</span><span class={sent ? '' : 'invisible'}>Sent</span></span>
					<Tip text="Send Ctrl+Alt+Del" />
				</button>
			</div>
			<span class="sr-only" role="status">{sent ? `Sent Ctrl+Alt+Del to ${machine.name}.` : linked ? '' : `${machine.name} can't be reached.`}</span>
		</div>

		<!-- Fitted, the whole screen shows; at 1:1 this box scrolls over it. Its own size never changes. -->
		<div class="relative">
			{#if stage !== 'shown'}
				<form class="grid aspect-video w-full place-items-center bg-panel p-8" onsubmit={signIn} data-anchor="remote-sign-in">
					<div class="flex w-full max-w-[380px] flex-col gap-4">
						<h3 class="font-display text-[26px] leading-tight font-semibold">Sign in to {machine.name}</h3>
						<p class="text-[14px] text-muted">With an account of {machine.name} that has a password. The password goes to {machine.name} alone and is not kept.</p>
						<label class="flex flex-col gap-1.5"><span class="micro text-muted">User name</span><input bind:this={userField} bind:value={user} autocomplete="off" spellcheck="false" placeholder="name or e-mail address" readonly={stage === 'signingIn'} class="field border border-ink bg-panel placeholder:text-muted" /></label>
						<label class="flex flex-col gap-1.5"><span class="micro text-muted">Password</span><input type="password" bind:value={password} autocomplete="off" readonly={stage === 'signingIn'} class="field border border-ink bg-panel" /></label>
						<button type="submit" class="cmd cmd-primary h-11 self-end px-5" aria-disabled={stage === 'signingIn' || undefined} inert={stage === 'signingIn'}>
							<span class="stack place-items-center"><span class={stage === 'signingIn' ? 'invisible' : ''}>Sign in</span><span class={stage === 'signingIn' ? '' : 'invisible'}>Signing in…</span></span>
						</button>
					</div>
				</form>
			{:else}
				<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
				<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
				<div bind:this={screen} role="group" tabindex="0" aria-label="Screen of {machine.name}" aria-describedby={telling ? 'remote-told' : undefined} class="aspect-video w-full bg-ground outline-offset-[-3px]! {fit ? 'overflow-hidden' : 'overflow-auto'} {linked ? '' : 'opacity-40'}" onkeydown={press} onkeyup={(e) => down.delete(e.code)} onblur={() => down.clear()} data-anchor="remote-screen">
					<SampleScreen name={machine.name} class={fit ? 'block size-full' : 'block h-[1080px] w-[1920px] max-w-none'} />
				</div>
			{/if}
			{#if telling}
				<div class="absolute bottom-[12%] left-1/2 flex w-max max-w-[calc(100%-32px)] -translate-x-1/2 items-center gap-6 border border-plate bg-plate py-3 pr-3 pl-5 text-onplate shadow-[0_10px_24px_rgb(0_0_0/0.25)] cut-br-9" data-anchor="remote-told">
					<div id="remote-told">
						<p class="text-[15px] font-semibold">Your keyboard now types on {machine.name}.</p>
						<p class="mt-2 flex flex-wrap items-center gap-1.5 text-[14px]">
							To get it back, hold the left
							{#each keys as k, i (k)}{#if i}<span aria-hidden="true">+</span>{/if} <kbd class="border border-onplate/50 px-1.5 py-0.5 font-mono text-[12px]">{k}</kbd>{/each}
						</p>
					</div>
					<button type="button" class="cmd h-9 border-onplate/50 text-onplate hover:border-onplate" onclick={told}>Got it</button>
				</div>
			{/if}
		</div>
	{/if}
</div>
