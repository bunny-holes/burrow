<script lang="ts">
	// The other side of where this computer is. At a place, the board holds the computers here and this panel those that are
	// elsewhere. Outside it is turned round: the board's room goes to the computers elsewhere, and this panel holds this
	// computer, alone. The box stays where it is, and Tailscale, the way between the two, keeps its line at the foot.
	import Icon from './Icon.svelte';
	import Marks from './Marks.svelte';
	import Ring from './Ring.svelte';
	import Plate from './Plate.svelte';
	import RemoteAction from './RemoteAction.svelte';
	import PlaceDialog from './PlaceDialog.svelte';
	import { getDesk } from '../context';
	import { farName, reachText } from './reach';
	import { travel } from './travel.svelte';

	const desk = getDesk();
	// Under their places; the last ones stand on no other desk, as after their place was forgotten, so they have no heading.
	const groups = $derived([...desk.places, undefined].map((place) => ({ place, all: desk.elsewhere.filter((f) => f.place?.id === place?.id) })).filter((g) => g.all.length));
	let naming = $state(false);

	const status = $derived({ on: 'On', off: 'Off', none: 'Not installed' }[desk.tailscale]);
	// What goes on without it is said too, so that it does not read as if Burrow had stopped.
	const note = $derived(
		desk.tailscale === 'on'
			? 'The way to computers at other places.'
			: `${desk.tailscale === 'off' ? 'Until it is on, other' : 'Without it, other'} places can't be reached.${desk.outside ? '' : ' Sharing here goes on.'}`,
	);

	async function place(change: () => void) {
		await travel.now(change);
		document.getElementById('place')?.focus();
	}
</script>

<!-- What it holds never sets its size (contain-size): the board beside it does, so a longer list scrolls. -->
<section class="relative flex h-[340px] flex-col border border-hair bg-panel cut-br-18 xl:h-auto xl:min-h-0 xl:flex-1" aria-labelledby="side-title" data-anchor="side">
	<Marks at={['tl', 'tr', 'bl']} />
	<h3 id="side-title" class="micro px-5 pt-5 pb-2 text-ink">{desk.outside ? 'Here' : 'Elsewhere'}</h3>

	{#if desk.outside}
		<div class="@container-size flex min-h-0 flex-1 flex-col items-center justify-center gap-3 px-5 pb-4 text-center contain-size">
			<div class="h-[82px] w-[142px] shrink-0 [@container(height<187px)]:hidden" style:view-transition-name={travel.name(desk.meId)} style:view-transition-class="still" data-anchor="here">
				<Plate name={desk.me?.name ?? ''} os={desk.me?.os ?? ''} class="border-ink bg-accent text-onaccent" top="opacity-80" />
			</div>
			<p class="text-[14px] leading-snug text-muted">Burrow does not know this network, so nothing is shared here.</p>
			<button type="button" class="cmd cmd-line h-11 w-full gap-2 px-0" onclick={() => (naming = true)}><Icon name="place" size={18} />Make this a place</button>
		</div>
	{:else}
		<div class="min-h-0 flex-1 overflow-y-auto px-3 pb-2 contain-size">
			{#each groups as g, i (g.place?.id ?? '')}
				{#if g.place}<h4 class="flex items-center gap-1.5 px-2 pt-2 pb-1 text-[13px] text-muted"><Icon name="place" size={14} />{g.place.name}</h4>
				{:else if i}<div class="mx-2 my-2 border-t border-faint"></div>{/if}
				<ul>
					{#each g.all as f (f.machine.id)}
						{@const m = f.machine}
						<!-- One that has a cell on this desk travels as its card. -->
						<li class="relative flex h-14 items-center gap-1 pr-1" style:view-transition-name={desk.onDesk(m.id) ? undefined : travel.name(m.id)} style:view-transition-class="computer">
							<button
								type="button"
								aria-label={farName(desk, f)}
								aria-pressed={desk.selectedId === m.id}
								class="flex h-12 flex-1 cursor-pointer items-center gap-3 px-2 text-left -outline-offset-2! hover:bg-panel2"
								onclick={() => desk.select(m.id)}
								data-computer={m.id}
								data-anchor="far-{m.id}"
							>
								<Ring kind={f.reach === 'linked' ? 'live' : 'offline'} size={20} class={f.reach === 'linked' ? '' : 'text-muted'} />
								<span class="min-w-0">
									<span class="block truncate font-display text-[16px] leading-tight font-semibold {f.reach === 'linked' ? '' : 'text-muted'}">{m.name}</span>
									<span class="block truncate font-mono text-[11.5px] text-muted tabular-nums">{reachText(desk, f)}</span>
								</span>
							</button>
							<RemoteAction id={m.id} at="left" />
							{#if desk.selectedId === m.id}<span class="brackets pointer-events-none absolute inset-y-0.5 inset-x-0" aria-hidden="true"></span>{/if}
						</li>
					{/each}
				</ul>
			{:else}
				<p class="px-2 pt-2 text-[14px] text-muted">Paired computers that are at another place show here.</p>
			{/each}
		</div>
	{/if}

	<div class="border-t border-hair px-5 pt-3 pb-5" data-anchor="tailscale">
		<p class="flex items-center gap-2 text-[14px] font-medium"><Icon name="tunnel" size={18} class={desk.tailscale === 'on' ? '' : 'text-muted'} />Tailscale<span class="ml-auto font-mono text-[12px] {desk.tailscale === 'on' ? 'text-muted' : 'text-accent-text'}">{status}</span></p>
		<!-- Two lines are kept for it, which the longest of its states takes. -->
		<p class="mt-1 h-9 text-[13px] leading-[18px] text-muted">{note}</p>
	</div>
</section>

<PlaceDialog bind:open={naming} onmade={(name) => place(() => desk.makePlace(name))} onjoined={(id) => place(() => desk.joinPlace(id))} />
