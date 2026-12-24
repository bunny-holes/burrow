<script lang="ts">
	import { tick } from 'svelte';
	import { setDesk } from '../../lib/context';
	import AppWindow from '../../lib/components/AppWindow.svelte';
	import AskDialog from '../../lib/components/AskDialog.svelte';
	import RemoteWindow from '../../lib/components/RemoteWindow.svelte';
	import RemoteFeedback from '../../lib/components/RemoteFeedback.svelte';
	import PairingDialog from '../../lib/components/PairingDialog.svelte';
	import PlaceDialog from '../../lib/components/PlaceDialog.svelte';
	import PlaceMark from '../../lib/components/PlaceMark.svelte';
	import Icon from '../../lib/components/Icon.svelte';
	import { Tray, type Network } from './tray.svelte';
	import TrayPanel from './TrayPanel.svelte';
	import Wallpaper from './Wallpaper.svelte';
	import SystemMarks from './SystemMarks.svelte';

	const tray = new Tray();
	const desk = setDesk(tray.desk);
	tray.platform(false);
	const networks: [Network, string][] = [['office','Office'],['home','Home'],['guest','Outside']];
	const situations = [
		['normal','Usual desk'], ['first','First run'], ['many','Many computers'], ['pair','Pairing request'],
		['away','Pointer away'], ['off','Remote Desktop off'], ['service','Service stopped'],
		['version','Different builds'], ['permission','No input access'], ['rdp','Inside an RDP session']
	] as const;
	type Situation = typeof situations[number][0];
	let situation = $state<Situation>('normal');
	let mac = $state(false);
	let light = $state(false);
	let left = $state(false);
	let hidden = $state(false);
	let overflow = $state(false);
	let quit = $state(false);
	let deskOpen = $state(false);
	let told = $state(false);
	let hint = $state(false);
	let reviewing = $state(false);
	let adding = $state(false);
	let popup = $state<'panel' | 'menu' | null>(null);
	let trigger = $state<HTMLButtonElement>();
	let reveal = $state<HTMLButtonElement>();
	let flyout = $state<HTMLDivElement>();
	const buried = $derived(!mac && hidden);
	const inSession = $derived(situation === 'rdp');
	const alert = $derived(!!tray.problem || !desk.running);
	const title = $derived(inSession ? `Remote session · ${tray.tip}` : tray.tip);

	function platform(isMac: boolean) {
		mac = isMac;
		tray.platform(mac);
		overflow = false;
	}
	function simulate(value: Situation) {
		situation = value;
		quit = hint = reviewing = false;
		if (value === 'service' || value === 'version' || value === 'permission') {
			tray.report(value);
			return;
		}
		tray.sample(value === 'first' || value === 'many' ? value : 'office');
		platform(mac);
		hidden = value === 'first';
		if (hidden) { dismiss(); hint = !mac; told = false; }
		if (value === 'pair') desk.askPairing();
		if (value === 'away') tray.pointerId = 'desk';
		if (value === 'off') desk.remoteSays('surface', 'off');
	}
	async function carry(network: Network) {
		await tray.move(network);
		tray.platform(mac);
	}
	function dismiss(restore = false) {
		popup = null;
		overflow = false;
		if (restore) (buried ? reveal : trigger)?.focus({preventScroll:true});
	}
	async function show(kind: 'menu' | 'panel') {
		if (popup === kind) { dismiss(true); return; }
		popup = kind;
		hint = false;
		await tick();
		if (kind === 'panel') flyout?.focus({preventScroll:true});
		else flyout?.querySelector('button')?.focus();
	}
	function outside(event: Event) {
		if (event.target instanceof Element && !event.target.closest('[data-burrow],[data-demo],dialog,[popover]')) dismiss();
	}
	function keys(e: KeyboardEvent) {
		if (document.querySelector('dialog:modal') || desk.remoteId) return;
		if (e.key === 'Escape' && (popup || overflow || hint)) {
			e.preventDefault();
			hint = false;
			dismiss(true);
		}
		if (e.target === trigger && ((e.shiftKey && e.key === 'F10') || e.key === 'ContextMenu')) {
			e.preventDefault();
			void show('menu');
		}
		if (e.key === 'Tab' && popup === 'panel' && flyout) {
			const actions = flyout.querySelectorAll<HTMLButtonElement>('button:not(:disabled):not([inert])');
			if (e.shiftKey ? e.target === actions[0] || e.target === flyout : e.target === actions[actions.length - 1]) {
				e.preventDefault();
				dismiss(true);
				return;
			}
		}
		if (e.key === 'Tab' && popup === 'menu') { dismiss(true); return; }
		if (popup !== 'menu' || !flyout?.contains(e.target as Node)) return;
		const items = [...flyout.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')];
		const index = items.indexOf(e.target as HTMLButtonElement);
		const next = { ArrowDown: index+1, ArrowUp: index-1, Home:0, End:items.length-1 }[e.key];
		if (next !== undefined) {
			e.preventDefault();
			items[(next+items.length)%items.length]?.focus();
		}
	}
	function openDesk() {
		dismiss(true);
		desk.tab = 'layout';
		deskOpen = true;
	}
	function closeDesk() {
		if (!deskOpen) return;
		deskOpen = false;
		hint = !told;
		told = true;
		dismiss(true);
	}
	async function restart() {
		simulate('normal');
		await tick();
		dismiss(true);
	}
</script>

<svelte:head><title>Burrow · Tray draft</title></svelte:head>
<svelte:window onkeydown={keys} onpointerdown={outside} onfocusin={outside} onblur={() => dismiss()} />

<main class="mx-auto max-w-[1120px] p-4 sm:p-6">
	<header data-demo class="mb-4 flex flex-wrap items-center gap-3">
		<a class="mr-auto flex items-center gap-2 font-display text-xl font-semibold" href="#/"><Icon name="arrow" class="rotate-180" />Burrow</a>
		<div class="flex" role="group" aria-label="Platform">
			{#each ['Windows','macOS'] as label, i (label)}
				<button type="button" class="cmd cmd-line {mac === !!i ? 'bg-plate text-onplate' : ''}" aria-pressed={mac === !!i} onclick={() => platform(!!i)}>{label}</button>
			{/each}
		</div>
		<div class="flex" role="group" aria-label="Simulate network">
			{#each networks as [id,label] (id)}
				<button type="button" class="cmd cmd-line {desk.network === id ? 'bg-plate text-onplate' : ''}" disabled={desk.between || quit} aria-pressed={desk.network === id} onclick={() => carry(id)}>{label}</button>
			{/each}
		</div>
		<select class="h-9 border border-ink bg-panel px-2 text-[14px] font-medium" aria-label="Sample" disabled={desk.between} value={situation} onchange={(e) => simulate(e.currentTarget.value as Situation)}>
			{#each situations as [id,label] (id)}<option value={id}>{label}</option>{/each}
		</select>
	</header>

	<section class="relative isolate h-[clamp(590px,calc(100dvh-162px),740px)] overflow-hidden border border-hair bg-panel2" aria-label={mac ? 'Mac desktop' : 'Windows desktop'} data-anchor="desktop">
		<Wallpaper />
		{#if inSession}
			<p class="absolute top-12 left-4 flex items-center gap-2 border bg-panel px-3 py-2 font-mono text-[13px]"><Icon name="remote" />Remote session</p>
		{/if}
		<div class="absolute inset-x-0 flex items-center justify-end gap-3 px-4 {mac ? 'top-0 h-9 border-b' : 'bottom-0 h-14 border-t'} border-hair {light ? 'bg-panel text-ink dark:bg-plate dark:text-onplate' : 'bg-plate text-onplate dark:bg-panel dark:text-ink'}" role="group" aria-label={mac ? 'Menu bar' : 'Taskbar'}>
			{#if !mac}
				<span aria-hidden="true" class="absolute hidden sm:flex {left ? 'left-5' : 'left-1/2 -translate-x-1/2'}"><Icon name="windows" size={26} /></span>
				<button type="button" class="grid size-8 cursor-pointer place-items-center hover:bg-current/15" aria-label="Show hidden icons" aria-expanded={overflow} data-burrow bind:this={reveal} onclick={() => {popup=null; overflow=!overflow; hint=false;}}>
					<Icon name="down" class={overflow ? '' : 'rotate-180'} />
				</button>
			{/if}
			{#if overflow && !mac && !popup}
				<div class="absolute right-40 bottom-16 flex h-14 items-center gap-3 border border-hair bg-panel pr-3 text-ink cut-tr-9 {buried && !quit ? 'pl-14' : 'pl-3'}" data-burrow>
					<Icon name="shield" /><Icon name="clipboard" />
				</div>
			{/if}
			{#if !quit && (!buried || (overflow && !popup))}
				<button type="button" bind:this={trigger} data-burrow data-anchor="tray-icon" aria-label={title} aria-haspopup={popup === 'menu' ? 'menu' : 'dialog'} aria-expanded={!!popup}
					class="group grid size-8 cursor-pointer place-items-center hover:bg-current/15 {buried ? 'absolute right-[238px] bottom-[76px] text-ink' : 'relative'} {popup ? 'bg-current/15' : ''}"
					onclick={() => show('panel')} oncontextmenu={(e) => {e.preventDefault(); void show('menu');}}>
					{#if desk.between}<span aria-hidden="true" class="font-mono text-[16px]">···</span>{:else}<PlaceMark size={16} mark={desk.here?.mark ?? null} />{/if}
					{#if alert}<span class="absolute top-0 right-0 grid size-3 place-items-center bg-accent font-mono text-[12px] leading-none font-bold text-onaccent" aria-hidden="true">!</span>
					{:else if desk.pairing}<span class="absolute top-0 right-0 size-2 bg-accent"></span>
					{:else if tray.pointer}<span class="absolute right-0 bottom-0"><Icon name="cursor" size={11} /></span>{/if}
					{#if !popup && !hint}<span class="pointer-events-none invisible absolute z-10 w-max max-w-[250px] border border-hair bg-panel px-3 py-1.5 text-left text-[13px] wrap-anywhere text-ink group-hover:visible group-focus-visible:visible {mac ? 'top-full' : 'bottom-[calc(100%+8px)]'} {buried ? 'left-0' : 'right-0'}">{title}</span>{/if}
				</button>
			{/if}
			<SystemMarks {mac} />
			<span class="text-right text-[13px] leading-[17px] tabular-nums">{#if mac}Thu 9:41 AM{:else}9:41 AM<br />12/24/2026{/if}</span>
		</div>

		{#if popup && !desk.remoteId}
			<div bind:this={flyout} tabindex="-1" data-burrow data-anchor="flyout" role={popup === 'menu' ? 'menu' : 'dialog'} aria-label={popup === 'menu' ? 'Burrow menu' : 'Burrow'}
				class="flyout absolute right-3 flex max-h-[calc(100%-76px)] flex-col border border-ink bg-panel text-ink shadow-xl shadow-ink/20 outline-none {mac ? 'from-top top-11 cut-br-16' : 'bottom-16 cut-tr-16'} {popup === 'menu' ? 'w-56 p-1.5' : 'w-[min(408px,calc(100%-24px))]'}">
				{#if popup === 'panel'}
					<TrayPanel {tray} {openDesk} add={() => (adding = true)} review={() => (reviewing = true)} />
				{:else}
					<button type="button" role="menuitem" class="cmd cmd-ghost h-10 justify-start" onclick={openDesk}>Open Burrow</button>
					<button type="button" role="menuitem" class="cmd cmd-ghost h-10 justify-start" disabled={!tray.canShare} onclick={() => {tray.setSharing(!desk.sharing); dismiss(true);}}>Turn sharing {desk.sharing ? 'off' : 'on'}</button>
					<button type="button" role="menuitem" class="cmd cmd-ghost h-10 justify-start border-t-faint" onclick={() => {dismiss(); quit=true; void tick().then(() => document.getElementById('tray-start')?.focus());}}>Quit</button>
				{/if}
			</div>
		{:else if hint}
			<div role="status" class="absolute right-3 flex w-[min(370px,calc(100%-24px))] items-center gap-4 border border-ink bg-panel p-4 text-[15px] cut-tr-12 {mac ? 'top-11' : 'bottom-16'}">
				<PlaceMark mark={desk.here?.mark ?? null} size={24} />
				<p>{#if buried && !told}Open <b>^</b> and select this mark to find Burrow. Keep it visible from taskbar settings.{:else}Burrow stays in the {mac ? 'menu bar' : 'tray'}. Select this mark to open the panel.{mac ? '' : ' If hidden, open ^ first.'}{/if}</p>
				<button type="button" aria-label="Dismiss tip" class="cmd cmd-ghost size-8 px-0" onclick={() => {hint=false;dismiss(true);}}><Icon name="close" /></button>
			</div>
		{/if}
		<span role="status" class="sr-only">{quit ? 'Burrow closed' : title}</span>
	</section>
	<footer class="mt-3 flex flex-wrap items-center gap-4 text-[14px]" data-demo>
		{#if quit}
			<button type="button" id="tray-start" class="cmd cmd-line" onclick={restart}>Start Burrow</button>
		{:else}
			<span class="mr-auto flex items-center gap-2"><PlaceMark mark={desk.here?.mark ?? null} size={16} />{buried ? 'Open ^ to find Burrow in hidden icons.' : 'Select the place mark. Right-click for commands.'}</span>
			{#if desk.pairing}<span>Sample code · {desk.pairingCode()}</span>{/if}
			{#if !mac}<label class="hidden items-center gap-2 sm:flex"><input type="checkbox" bind:checked={left} />Left align</label><label class="flex items-center gap-2"><input type="checkbox" checked={hidden} onchange={() => {dismiss();hidden=!hidden;}} />Hide in overflow</label>{/if}
			<label class="flex items-center gap-2"><input type="checkbox" bind:checked={light} />Light bar</label>
		{/if}
	</footer>
</main>

{#if deskOpen}
	<dialog aria-label="Burrow desk" class="m-auto max-h-[96vh] w-[min(1326px,96vw)] max-w-none overflow-auto bg-panel p-0 text-ink backdrop:bg-ink/40" {@attach el => {el.showModal();return () => el.close();}} onclose={closeDesk}>
		<AppWindow onclose={closeDesk} />
	</dialog>
{:else if !quit}
	<RemoteFeedback />
	<RemoteWindow compact onreturn={() => flyout?.focus({preventScroll:true})} />
	<AskDialog />
	{#if reviewing && desk.pairing}<PairingDialog />{/if}
	{#if adding}<PlaceDialog onclose={() => (adding=false)} />{/if}
{/if}

<style>
	.flyout { --distance: 12px; }
	.from-top { --distance: -12px; }
	@media (prefers-reduced-motion: no-preference) {
		.flyout { animation: slide 170ms ease-out; }
		@keyframes slide {
			from { opacity: 0; transform: translateY(var(--distance)); }
		}
	}
</style>
