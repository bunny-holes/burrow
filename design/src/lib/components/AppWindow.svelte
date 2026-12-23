<script lang="ts">
	import Marks from './Marks.svelte';
	import Logo from './Logo.svelte';
	import Icon, { type IconName } from './Icon.svelte';
	import Swap from './Swap.svelte';
	import Tip from './Tip.svelte';
	import Hold from './Hold.svelte';
	import HoldCursor from './HoldCursor.svelte';
	import Toast from './Toast.svelte';
	import NoticeCard from './NoticeCard.svelte';
	import AskDialog from './AskDialog.svelte';
	import PairingDialog from './PairingDialog.svelte';
	import DebugWindow from './DebugWindow.svelte';
	import PlaceMenu from './PlaceMenu.svelte';
	import RemoteWindow from './RemoteWindow.svelte';
	import { tick } from 'svelte';
	import LayoutView from './LayoutView.svelte';
	import SettingsView from './SettingsView.svelte';
	import LogView from './LogView.svelte';
	import { getDesk } from '../context';
	import { TABS, type Tab } from '../desk.svelte';

	const desk = getDesk();

	const tabs: Record<Tab, { name: string; icon: IconName }> = {
		layout: { name: 'Desk', icon: 'layout' },
		settings: { name: 'Settings', icon: 'settings' },
		log: { name: 'Log', icon: 'log' },
	};
	// The toolbar carries the few facts worth a glance; each has a fixed width so a changing number never moves the run button.
	const meta = $derived([
		{ key: 'who', icon: 'link' as IconName, label: 'Connected', value: `${desk.running ? desk.linked : 0}/${desk.paired}` },
		// Whose own mouse and keyboard are in use. Every computer can take control; nobody is the server.
		// Until the OS lets Burrow use the mouse and keyboard, nobody can be in control here, and this is where it says so.
		{ key: 'lead', icon: 'cursor' as IconName, label: 'In control', value: !desk.running || desk.outside ? '—' : !desk.inputAllowed ? 'No access' : (desk.lead?.name ?? '—') },
		{ key: 'ping', icon: 'pulse' as IconName, label: 'Latency', value: desk.worst === null ? '—' : `${desk.worst} ms` },
		{ key: 'port', icon: 'port' as IconName, label: 'Port', value: String(desk.port) },
		{ key: 'tls', icon: 'lock' as IconName, label: 'Key exchange', value: 'ML-KEM' },
	]);
	// Icon (16px) + gap (6px) + the longest value each slot can hold, in monospace characters.
	const metaWidth: Record<string, string> = { who: 'w-[calc(5ch+22px)]', lead: 'w-[calc(10ch+22px)]', ping: 'w-[calc(5ch+22px)]', port: 'w-[calc(5ch+22px)]', tls: 'w-[calc(6ch+22px)]' };
	let debugOpen = $state(false);
	// While sharing, the keep-alive doubles as a latency probe once a second.
	$effect(() => {
		if (!desk.running) return;
		const t = setInterval(() => desk.ping(), 1000);
		return () => clearInterval(t);
	});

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

	// Which hold was let go of too early, so the screen can say to keep holding.
	let holdHint = $state<'stop' | 'start' | null>(null);
	let hintTimer: ReturnType<typeof setTimeout> | undefined;
	const statusKey = $derived(holdHint ? (`hold-${holdHint}` as const) : desk.running ? 'sharing' : 'stopped');
	const statusText = $derived({
		// Who is in control is left out: it changes all the time, and this line is read out each time it changes.
		// Where this computer is comes first: the desk, and whether anything is shared, follow from it.
		sharing: desk.between
			? 'The network changed'
			: desk.outside
				? 'Outside. Nothing is shared on this network'
				: `${desk.here ? `At ${desk.here.name}. ` : ''}Sharing with ${desk.live} of ${desk.peers}`,
		stopped: 'Stopped',
		'hold-stop': 'Keep holding to stop',
		'hold-start': 'Keep holding to start',
	});
	// New computers wait on the Desk shelf; the Desk tab carries a dot while another tab is open.
	const badge = $derived(desk.newcomers.length > 0 && desk.tab !== 'layout');

	function focusById(id: string) {
		document.getElementById(id)?.focus();
	}
	// One place, two holds: hold to start, hold to stop. Focus follows to the button that takes its place.
	async function setRunning(on: boolean) {
		desk.running = on;
		holdHint = null;
		await tick();
		focusById(on ? 'run-stop' : 'run-start');
	}
	function hintHold(which: 'stop' | 'start') {
		holdHint = which;
		clearTimeout(hintTimer);
		hintTimer = setTimeout(() => (holdHint = null), 1600);
	}
	function tabKeys(e: KeyboardEvent) {
		const i = TABS.indexOf(desk.tab);
		const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
		const to = e.key === 'Home' ? 0 : e.key === 'End' ? TABS.length - 1 : step ? (i + step + TABS.length) % TABS.length : -1;
		if (to < 0) return;
		e.preventDefault();
		desk.tab = TABS[to];
		focusById(`tab-${TABS[to]}`);
	}
	function shortcuts(e: KeyboardEvent) {
		if ((e.metaKey || e.ctrlKey) && ['1', '2', '3'].includes(e.key)) {
			e.preventDefault();
			desk.tab = TABS[+e.key - 1];
		}
	}
</script>

<svelte:window onkeydown={shortcuts} />

<div class="relative flex flex-col border border-ink bg-panel shadow-[0_18px_26px_rgb(0_0_0/0.14)] cut-tr-30 cut-bl-30" data-anchor="window">
	<Marks at={['tl', 'br']} />
	<div class="flex h-10 items-center gap-4 border-b border-hair pr-14 pl-5">
		<span class="flex items-center gap-2">
			{#each [0, 1, 2] as i (i)}
				<svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
					<circle cx="7" cy="7" r="6" class="fill-none stroke-ink" />
					{#if i === 0}<circle cx="7" cy="7" r="2.5" class="fill-accent" />{/if}
				</svg>
			{/each}
		</span>
		<span class="flex items-center gap-2"><Logo size={20} /><span class="micro text-ink">Burrow</span></span>
	</div>

	<div class="flex flex-wrap items-center gap-x-7 gap-y-4 border-b border-hair px-5 py-4" data-anchor="toolbar">
		<!-- The screen you are on. Every name takes the same place, so switching never moves the toolbar. -->
		<h1 class="flex items-center gap-3">
			<Icon name={tabs[desk.tab].icon} size={28} />
			<Swap value={desk.tab} options={Object.fromEntries(TABS.map((t) => [t, tabs[t].name])) as Record<Tab, string>} class="font-display text-[26px] leading-none font-semibold" />
		</h1>
		{#if desk.hasPlaces}<PlaceMenu />{/if}

		<div class="ml-auto flex items-center gap-5">
			<span class="sr-only" role="status">{statusText[statusKey]}</span>
			<span class="sr-only" role="status">{turnedOn}</span>
			<dl class="flex items-center gap-4 font-mono text-[13px] {desk.running ? '' : 'text-muted'}" data-anchor="status">
					{#each meta as x (x.key)}
						<div class="group relative flex items-center justify-end gap-1.5 {metaWidth[x.key]}">
							<dt><Icon name={x.icon} size={16} class="text-muted" /><span class="sr-only">{x.label}</span></dt>
							<dd class="truncate tabular-nums">{x.value}</dd>
							<Tip text={x.label} />
						</div>
					{/each}
				</dl>
				<!-- The button shows the state like a power switch: ⏻ in orange while on, a bare O while off. Holding flips it. -->
				<div class="stack" data-anchor="run">
				<Hold id="run-stop" aria-label="Stop" class="group relative cmd cmd-primary size-12 px-0 {desk.running ? '' : 'invisible'}" inert={!desk.running} hint="Hold to stop" onhold={() => setRunning(false)} onshort={() => hintHold('stop')}>
					{#snippet children(holding)}
						<span class="grid place-items-center {holding ? 'scale-90' : ''} transition-transform {holdHint === 'stop' ? 'motion-safe:animate-nudge' : ''}"><Icon name="power" size={22} /></span>
						<Tip text="Hold to stop" />
					{/snippet}
				</Hold>
				<Hold id="run-start" aria-label="Start" class="group relative cmd cmd-line size-12 px-0 {desk.running ? 'invisible' : ''}" inert={desk.running} hint="Hold to start" onhold={() => setRunning(true)} onshort={() => hintHold('start')}>
					{#snippet children(holding)}
						<span class="grid place-items-center {holding ? 'text-accent' : 'text-muted'} {holdHint === 'start' ? 'motion-safe:animate-nudge' : ''}"><Icon name="off" size={22} /></span>
						<Tip text="Hold to start" />
					{/snippet}
				</Hold>
			</div>
		</div>
	</div>

	<div class="grid grid-cols-[minmax(0,1fr)] md:grid-cols-[64px_minmax(0,1fr)]">
		<div
			role="tablist"
			aria-label="Sections"
			aria-orientation="vertical"
			tabindex="-1"
			onkeydown={tabKeys}
			class="flex gap-1 border-b border-hair p-2 md:flex-col md:items-center md:border-r md:border-b-0 md:py-4"
		>
			{#each TABS as id (id)}
				{@const t = tabs[id]}
				<button
					type="button"
					role="tab"
					id="tab-{id}"
					aria-label={t.name}
					aria-selected={desk.tab === id}
					aria-controls="panel-{id}"
					tabindex={desk.tab === id ? 0 : -1}
					class="group relative grid size-12 shrink-0 cursor-pointer place-items-center {desk.tab === id ? 'bg-panel2 text-ink' : 'text-muted hover:text-ink'}"
					onclick={() => (desk.tab = id)}
					data-anchor="nav-{id}"
				>
					<span class="absolute bottom-0 left-2 right-2 h-[3px] bg-accent-on-panel2 md:top-2 md:bottom-2 md:left-0 md:right-auto md:h-auto md:w-[3px] {desk.tab === id ? '' : 'invisible'}"></span>
					<Icon name={t.icon} size={22} />
					{#if id === 'layout'}<span class="absolute top-2 right-2 size-2 bg-accent {badge ? '' : 'invisible'}"></span>{/if}
					<Tip text={t.name} at="right" />
				</button>
			{/each}
		</div>

		<!-- Every panel shares one grid cell, so the window keeps the size of the tallest one. News from outside floats
		     over its top right corner. -->
		<div class="stack relative min-w-0">
			{#each TABS as id (id)}
				{@const on = desk.tab === id}
				<div role="tabpanel" id="panel-{id}" aria-labelledby="tab-{id}" class="min-w-0 p-5 md:p-6 {on ? '' : 'invisible'}" inert={!on}>
					{#if id === 'layout'}
						<!-- One board on every computer: the layout is shared, so there is no separate client screen. -->
						<LayoutView />
					{:else if id === 'settings'}
						<SettingsView />
					{:else}
						<LogView />
					{/if}
				</div>
			{/each}
			<NoticeCard />
		</div>
	</div>

	<div class="micro flex min-h-9 flex-wrap items-center gap-4 border-t border-hair pr-5 pl-12">
		<button type="button" aria-label="Debug window" aria-pressed={debugOpen} class="group relative -ml-2 grid size-7 place-items-center {debugOpen ? 'text-accent' : 'text-muted hover:text-ink'}" onclick={() => (debugOpen = !debugOpen)}>
			<Icon name="pulse" size={16} /><Tip text="Debug window" at="top" />
		</button>
		<span class="ml-auto">Draft 04</span>
	</div>
	<Toast />
</div>

<HoldCursor />
<AskDialog />
<PairingDialog />
<DebugWindow bind:open={debugOpen} />
<RemoteWindow />
