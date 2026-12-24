<script lang="ts">
	// This computer is on a network that is not a place, so there is no desk to draw. Its room goes to what still works from
	// here: the screens of the computers that answer over Tailscale. The boxes are the board's and the shelf's, so nothing
	// around them moves; without cells there is nothing to arrange, and without joins nothing to cross.
	import Icon from './Icon.svelte';
	import Ring from './Ring.svelte';
	import PlaceMark from './PlaceMark.svelte';
	import Plate from './Plate.svelte';
	import RemoteAction from './RemoteAction.svelte';
	import { getDesk } from '../context';
	import { COLS } from '../desk.svelte';
	import { osIcon } from '../os';
	import { farName, reachText } from './reach';
	import { travel } from './travel.svelte';

	const desk = getDesk();
	const linked = $derived(desk.elsewhere.filter((f) => f.reach === 'linked'));
	// Two take the whole room. From three on there are two rows of them, so each is drawn closer; more than four scroll.
	const close = $derived(linked.length > 2);
	const rest = $derived(desk.elsewhere.filter((f) => f.reach !== 'linked'));
	const slots = $derived([...rest, ...Array<null>(Math.max(0, COLS - rest.length)).fill(null)]);
	const why = $derived(desk.between ? 'The network changed.' : { on: 'None of them answers.', off: 'Tailscale is off on this computer.', none: 'Tailscale is not installed on this computer.' }[desk.tailscale]);
</script>

<section class="relative aspect-[80/36] overflow-y-auto border border-hair bg-panel2 p-6" aria-label="Elsewhere" data-anchor="board">
	{#if linked.length}
		<ul class="grid min-h-full auto-rows-fr grid-cols-2 gap-6">
			{#each linked as f (f.machine.id)}
				{@const m = f.machine}
				<li class="relative flex min-h-[158px] flex-col border border-ink bg-panel cut-tr-18" style:view-transition-name={travel.name(m.id)} style:view-transition-class="computer" data-anchor="reach-{m.id}">
					<button type="button" aria-label={farName(desk, f)} aria-pressed={desk.selectedId === m.id} class="flex flex-1 cursor-pointer flex-col px-5 {close ? 'pt-3' : 'pt-4'} text-left" onclick={() => desk.select(m.id)} data-computer={m.id}>
						<span class="flex w-full items-center gap-2 pr-3 text-[14px] text-muted"><Icon name={osIcon(m.os)} size={18} /><span class="ml-1 flex items-center gap-2 font-semibold text-ink"><PlaceMark mark={f.place?.mark ?? null} /><span class="truncate">{f.place?.name ?? 'No place'}</span></span><Ring kind="live" size={20} class="ml-auto text-ink" /></span>
						<span class="my-auto w-full">
							<span class="block truncate font-display {close ? 'text-[26px]' : 'text-[36px]'} leading-tight font-semibold">{m.name}</span>
							<span class="mt-1 flex items-center gap-2 font-mono text-[13px] text-muted tabular-nums"><Icon name="tunnel" size={16} />{reachText(desk, f)}</span>
						</span>
					</button>
					<div class={close ? 'px-5 pt-2 pb-4' : 'p-5 pt-3'}>
						{#if m.os.startsWith('Windows')}
							<!-- One signal: the chosen computer's button is the orange one. The others open theirs just the same. -->
							<RemoteAction id={m.id} look={close ? 'line' : 'hero'} strong={desk.selectedId === m.id} />
						{:else}<p class="flex {close ? 'h-11' : 'h-12'} items-center text-[14px] text-muted">Remote Desktop opens Windows computers only.</p>{/if}
					</div>
					{#if desk.selectedId === m.id}<span class="brackets pointer-events-none absolute -inset-[7px] [--c:var(--color-accent-on-panel2)]" aria-hidden="true"></span>{/if}
				</li>
			{/each}
		</ul>
	{:else}
		<div class="grid h-full place-content-center justify-items-center gap-3 text-center">
			<Icon name="tunnel" size={44} class="text-muted" />
			<p class="font-display text-[24px] leading-tight font-semibold">No computer can be reached from here</p>
			<p class="text-[15px] text-muted">{why}</p>
		</div>
	{/if}
</section>

<section class="mt-4 grid auto-cols-[20%] grid-flow-col overflow-x-auto overflow-y-hidden border border-dashed border-hair" aria-label="Not answering" tabindex="-1" data-anchor="tray">
	{#each slots as f, i (f ? f.machine.id : `empty-${i}`)}
		<div class="relative flex flex-col {i ? 'border-l border-dashed border-hair' : ''}">
			<div class="relative grid aspect-[4/3]">
				{#if f}
					{@const m = f.machine}
					<div class="relative mx-[11%] mt-[10.5%] mb-[19.5%]" style:view-transition-name={travel.name(m.id)} style:view-transition-class="computer" data-anchor="silent-{m.id}">
						<button type="button" aria-label={farName(desk, f)} aria-pressed={desk.selectedId === m.id} class="block size-full cursor-pointer text-left" onclick={() => desk.select(m.id)} data-computer={m.id}>
							<Plate name={m.name} os={m.os} class="border-dashed border-hair text-muted">
								{#snippet corner()}<span class="mr-auto ml-1.5 flex items-center gap-1 text-[12px] leading-none"><PlaceMark mark={f.place?.mark ?? null} size={16} /><span class="truncate">{f.place?.name ?? 'No place'}</span></span><Ring kind="offline" size={14} />{/snippet}
							</Plate>
						</button>
						{#if desk.selectedId === m.id}<span class="brackets pointer-events-none absolute -inset-[6px]" aria-hidden="true"></span>{/if}
					</div>
				{/if}
			</div>
			<span class="h-3"></span>
		</div>
	{/each}
</section>
