<script lang="ts">
	import Marks from './Marks.svelte';
	import Icon from './Icon.svelte';
	import Ring from './Ring.svelte';
	import Tip from './Tip.svelte';
	import Plate from './Plate.svelte';
	import RemoteAction from './RemoteAction.svelte';
	import OutsideView from './OutsideView.svelte';
	import SidePanel from './SidePanel.svelte';
	import { fade } from 'svelte/transition';
	import { getDesk } from '../context';
	import { COLS, ROWS, spaced, type Machine } from '../desk.svelte';
	import { osIcon } from '../os';
	import { toast } from './notice.svelte';
	import { asker } from './ask.svelte';
	import { listed, remoteNote } from './reach';
	import { travel } from './travel.svelte';

	const desk = getDesk();
	// The inspector says how the link to the selected computer is protected; TLS is always 1.3, the key exchange is what can differ.
	const secured = $derived(!!desk.selected && desk.isLinked(desk.selected.id));
	// Without places (the desk the app has today, which the site draws) there is one desk and nothing beside it.
	const places = $derived(desk.hasPlaces);

	let board = $state<HTMLDivElement>();
	// The site can draw the same 80:36 board before the browser measures it.
	let { staticWidth = 0 }: { staticWidth?: number } = $props();
	let width = $state(0);
	let height = $state(0);
	const bw = $derived(width || staticWidth);
	const bh = $derived(height || staticWidth * 36 / 80);
	// While dragging, the card snaps from cell to cell under the pointer; dropping it on a computer swaps the two.
	// A computer dragged up from the shelf has tray set; it shows as a ghost in the cell under the pointer.
	let drag = $state<{ id: string; col: number; row: number; tray?: boolean } | null>(null);

	const cw = $derived(bw / COLS);
	const ch = $derived(bh / ROWS);
	// A card fills 78% of its cell's width and 60% of its height. The grid places the cards with the same margins
	// (percent margins are taken from the cell width; a cell is 4:3), and the joins drawn in SVG use this box.
	const box = (c: number, r: number) => ({ x: c * cw + cw * 0.11, y: r * ch + ch * 0.14, w: cw * 0.78, h: ch * 0.6 });
	const cell = 'mx-[11%] mt-[10.5%] mb-[19.5%]';
	const colAt = ['col-start-1', 'col-start-2', 'col-start-3', 'col-start-4', 'col-start-5'];
	const rowAt = ['row-start-1', 'row-start-2', 'row-start-3'];
	const sel = $derived(desk.selected);
	const far = $derived(sel && desk.far(sel.id));
	const desks = $derived(sel ? desk.placesOf(sel.id).map((p) => p.name) : []);
	const note = $derived(sel ? remoteNote(desk, sel) : '');
	// Placing a found computer, by its Place button or by dragging it: the board shows where it can go.
	let picking = $state<string | null>(null);
	const target = $derived(picking ?? (drag?.tray ? drag.id : null));
	const targetName = $derived(target ? (desk.entry(target)?.machine.name ?? '') : '');
	// A computer placed here waits for its user to type the code this computer shows.
	const waiting = $derived(desk.machines.find((m) => m.status === 'waiting'));
	const hint = $derived(desk.removed ? 'removed' : waiting ? 'waiting' : 'none');

	// The answer to placing it: it said no, so its card went back to the shelf.
	$effect(() => {
		const d = desk.declined;
		if (!d) return;
		toast.show({ icon: 'close', parts: [d.name, 'declined'], say: `${d.name} declined.` });
		desk.declined = null;
	});


	// A removed computer can be put back for a few seconds.
	$effect(() => {
		if (!desk.removed) return;
		const t = setTimeout(() => (desk.removed = null), 8000);
		return () => clearTimeout(t);
	});

	function down(e: PointerEvent, m: Machine) {
		desk.select(m.id);
		if (!desk.movable(m)) {
			locked(m);
			return;
		}
		drag = { id: m.id, col: m.col, row: m.row };
		(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
	}
	function move(e: PointerEvent) {
		if (!drag || !board) return;
		const r = board.getBoundingClientRect();
		const c = Math.floor((e.clientX - r.left) / (r.width / COLS));
		const rr = Math.floor((e.clientY - r.top) / (r.height / ROWS));
		if (desk.inside(c, rr)) {
			drag.col = c;
			drag.row = rr;
		} else if (drag.tray) drag.col = drag.row = -1;
	}
	function up() {
		if (!drag) return;
		if (!drag.tray) desk.move(drag.id, drag.col, drag.row);
		else if (drag.col >= 0 && desk.at(drag.col, drag.row)) refuse(drag.col, drag.row);
		else if (drag.col >= 0 && desk.place(drag.id, { col: drag.col, row: drag.row })) picking = null;
		drag = null;
	}
	// Taking a computer off the desk is asked first.
	// A computer arranged on the other side can only end the pairing, which takes it off both desks.
	async function removeAsk(m: Machine) {
		// The pairing is one for every place, so ending it takes the computer off the desks of the others too.
		const others = desk.placesOf(m.id).filter((p) => p.id !== desk.placeId).map((p) => p.name);
		const too = others.length ? `It comes off the ${listed(others)} ${others.length > 1 ? 'desks' : 'desk'} too. ` : '';
		if (!desk.onDesk(m.id)) {
			const end = await asker.ask({ icon: 'trash', title: `End pairing with ${m.name}?`, detail: `${too}Pairing again starts with a new code, with the two in one place.`, yes: 'End pairing' });
			if (end) desk.removeFar(m.id);
			return;
		}
		const yes = await asker.ask(
			m.arrangedOn
				? { icon: 'trash', title: `End pairing with ${m.name}?`, detail: `It comes off the desk here and on ${m.name}. ${too}Pairing again starts with a new code.`, yes: 'End pairing' }
				: { icon: 'trash', title: `Remove ${m.name}?`, detail: `${too}It goes back to the shelf, where it can be placed again.`, yes: 'Remove' },
		);
		if (yes) desk.remove(m.id);
	}
	const cellName = (c: number, r: number) => `${String.fromCharCode(65 + c)}${r + 1}`;
	// A card the other computer arranges does not move here; the popup says where it does. This computer stays in the
	// middle without a word: it is where every desk starts from.
	function locked(m: Machine) {
		if (!m.arrangedOn) return;
		const on = desk.machines.find((x) => x.id === m.arrangedOn)?.name ?? m.name;
		toast.show({ icon: 'layout', parts: [`Arranged on ${on}`], say: `This card is arranged on ${on}, so only ${on} moves it.` });
	}
	// Dropping on a filled cell does nothing to the board; the popup says why.
	function refuse(c: number, r: number) {
		const who = desk.at(c, r);
		if (!who) return;
		toast.show({ icon: 'close', parts: [who.name], say: `${cellName(c, r)} is taken by ${who.name}.` });
	}
	function trayDown(e: PointerEvent, id: string) {
		if (e.button !== 0) return;
		drag = { id, col: -1, row: -1, tray: true };
		try {
			(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
		} catch {
			// A pointer the browser does not know (a synthetic one) cannot be captured; the drag still works.
		}
	}
	// The shelf under the board has the board's five columns and the same cells, so a found computer looks exactly
	// like the screen it will become. Its rows are never dropped; empty cells keep the columns.
	const slots = $derived([...desk.found, ...Array<null>(Math.max(0, COLS - desk.found.length)).fill(null)]);
	const shelf = {
		new: { plate: 'border-accent bg-panel', ring: 'new' },
		ignored: { plate: 'border-dashed border-hair text-muted', ring: 'empty' },
		placed: { plate: 'border-dashed border-hair text-muted', ring: 'live' },
	} as const;
	function key(e: KeyboardEvent, m: Machine) {
		const d = ({ ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] } as Record<string, [number, number]>)[e.key];
		if (!d) return;
		e.preventDefault();
		desk.select(m.id);
		if (!desk.movable(m)) locked(m);
		else desk.nudge(m.id, d[0], d[1]);
	}

	// The plate says the state: orange is this computer, white is connected, hatched is offline. A cursor in the corner
	// marks the one in control, which can be any of them.
	const look = {
		this: { plate: 'bg-accent text-onaccent', state: 'this computer' },
		connected: { plate: 'bg-panel', state: 'connected' },
		waiting: { plate: 'border-dashed bg-panel', state: 'waiting for its code' },
		offline: { plate: 'hatch text-muted', state: 'offline' },
	};
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (picking = null)} />

<div class="grid gap-6 xl:grid-cols-[minmax(0,1fr)_260px]">
	<div class="flex min-w-0 flex-col gap-5">
		<div class="overflow-x-auto pb-2">
			<div class="grid min-w-[620px]">
				{#if desk.outside}
				<OutsideView />
				{:else}
				<div bind:this={board} bind:clientWidth={width} bind:clientHeight={height} class="relative grid aspect-[80/36] grid-cols-5 grid-rows-3 border border-hair bg-panel2" data-anchor="board">
					{#if bw}
						<svg class="absolute inset-0" viewBox="0 0 {bw} {bh}" width={width || '100%'} height={height || '100%'} aria-hidden="true">
							<!-- The cells, as dashed lines; the crosses mark where they meet. -->
							{#each Array(COLS - 1) as _, c (c)}
								<line x1={(c + 1) * cw} y1="0" x2={(c + 1) * cw} y2={bh} class="stroke-hair opacity-70" stroke-dasharray="3 5" />
							{/each}
							{#each Array(ROWS - 1) as _, r (r)}
								<line x1="0" y1={(r + 1) * ch} x2={bw} y2={(r + 1) * ch} class="stroke-hair opacity-70" stroke-dasharray="3 5" />
							{/each}
							{#each Array((COLS + 1) * (ROWS + 1)) as _, i (i)}
								{@const x = (i % (COLS + 1)) * cw}
								{@const y = Math.floor(i / (COLS + 1)) * ch}
								<path d="M{x - 4} {y}H{x + 4}M{x} {y - 4}V{y + 4}" class="stroke-hair" />
							{/each}
							<!-- The joins are drawn once the computers of a new place have arrived. -->
							{#if !travel.on}
							<g in:fade={{ duration: 180 }}>
							{#each desk.links as k (k.key)}
								{@const a = box(k.from.col, k.from.row)}
								{@const b = box(k.to.col, k.to.row)}
								{@const p = k.dir === 'h' ? { x1: a.x + a.w, y1: a.y + a.h / 2, x2: b.x, y2: b.y + b.h / 2 } : { x1: a.x + a.w / 2, y1: a.y + a.h + 9, x2: b.x + b.w / 2, y2: b.y }}
								{@const cx = (p.x1 + p.x2) / 2}
								{@const cy = (p.y1 + p.y2) / 2}
								{@const lat = k.live ? desk.latency((k.from.status === 'this' ? k.to : k.from).id) : null}
								<line x1={p.x1} y1={p.y1} x2={p.x2} y2={p.y2} class={k.live ? 'stroke-accent-on-panel2' : 'stroke-muted/75'} stroke-dasharray={k.live ? undefined : '3 3'} />
								<circle {cx} {cy} r="7.5" class="fill-panel2 {k.live ? 'stroke-accent-on-panel2' : 'stroke-muted/75'}" stroke-dasharray={k.live ? undefined : '2 2'} />
								{#if k.live}<circle {cx} {cy} r="2.5" class="fill-accent-on-panel2" />{/if}
								{#if lat !== null}<text x={cx} y={k.dir === 'h' ? cy - 14 : cy} dx={k.dir === 'h' ? 0 : 14} dy={k.dir === 'h' ? 0 : 4} text-anchor={k.dir === 'h' ? 'middle' : 'start'} class="fill-muted font-mono text-[11px] tabular-nums">{lat} ms</text>{/if}
							{/each}
							</g>
							{/if}
						</svg>

						{#each desk.machines as m (m.id)}
							{@const l = look[m.status]}
							{@const dragging = drag?.id === m.id}
							{@const col = dragging ? drag!.col : m.col}
							{@const row = dragging ? drag!.row : m.row}
							{@const lead = desk.running && desk.leadId === m.id}
							<div
								role="button"
								tabindex="0"
								aria-label="{m.name}, column {String.fromCharCode(65 + m.col)}, row {m.row + 1}, {l.state}{m.code ? `, code ${spaced(m.code)}` : ''}{m.arrangedOn ? `, arranged on ${desk.machines.find((x) => x.id === m.arrangedOn)?.name ?? m.name}` : ''}{lead ? ', in control' : ''}"
								aria-pressed={desk.selectedId === m.id}
								class="relative touch-none select-none focus-visible:outline-accent-on-panel2 {cell} {colAt[col]} {rowAt[row]} {dragging ? 'z-30 cursor-grabbing opacity-80' : desk.movable(m) ? 'z-10 cursor-grab' : 'z-10'}"
								onpointerdown={(e) => down(e, m)}
								onpointermove={move}
								onpointerup={up}
								onpointercancel={() => (drag = null)}
								onkeydown={(e) => key(e, m)}
								style:view-transition-name={travel.name(m.id)}
								style:view-transition-class={m.status === 'this' ? 'still' : 'computer'}
								data-computer={m.id}
								data-anchor="card-{m.id}"
							>
								<Plate name={m.name} os={m.os} class="border-ink {l.plate}" top="opacity-80">
									{#snippet corner()}
										<!-- In control: this computer's own mouse and keyboard are the ones in use. Any computer can be. -->
										<span class={lead ? '' : 'invisible'} data-lead={lead || undefined}><Icon name="cursor" size={14} /></span>
									{/snippet}
									<!-- Placed here and waiting: the code its user types there. -->
									{#if m.code}<div class="mt-0.5 font-mono text-[12px] tabular-nums text-muted" data-code>{spaced(m.code)}</div>{/if}
								</Plate>
								<!-- The stand under the screen. -->
								<span class="absolute top-full left-1/2 h-[9px] w-px bg-ink {dragging ? 'invisible' : ''}" aria-hidden="true"></span>
								<span class="absolute top-[calc(100%+9px)] left-1/2 h-px w-[30px] -translate-x-1/2 bg-ink {dragging ? 'invisible' : ''}" aria-hidden="true"></span>
								{#if desk.selectedId === m.id}<span class="brackets pointer-events-none absolute -inset-[6px] [--c:var(--color-accent-on-panel2)]" aria-hidden="true"></span>{/if}
							</div>
						{/each}

						<!-- Choosing a cell: free cells light up and take the computer, filled cells are hatched and refuse it. -->
						{#if target}
							{#each Array(ROWS * COLS) as _, i (i)}
								{@const c = i % COLS}
								{@const r = Math.floor(i / COLS)}
								{@const over = !!drag?.tray && drag.col === c && drag.row === r}
								{#if desk.at(c, r)}
									{@const who = desk.at(c, r)!}
									<button
										type="button"
										tabindex="-1"
										aria-disabled="true"
										aria-label="{cellName(c, r)} is taken by {who.name}"
										class="group relative z-20 cursor-not-allowed {cell} {colAt[c]} {rowAt[r]}"
										onclick={() => refuse(c, r)}
										data-blocked
									>
										<span class="absolute inset-0 bg-[repeating-linear-gradient(135deg,var(--color-muted)_0_1px,transparent_1px_6px)] opacity-80 {over ? 'invisible' : 'group-hover:invisible'}"></span>
										<!-- Over a filled cell: the screen goes dark and one cross runs corner to corner. -->
										<span class="absolute inset-0 overflow-hidden bg-black/60 cut-tr-11 {over ? '' : 'invisible group-hover:visible'}">
											<svg class="absolute inset-0 size-full" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
												<path d="M0 0L100 100M100 0L0 100" class="stroke-white stroke-[2.5]" vector-effect="non-scaling-stroke" />
											</svg>
										</span>
									</button>
								{:else}
									<button
										type="button"
										aria-label="Put {targetName} here"
										class="relative z-20 grid cursor-pointer place-items-center border border-accent-on-panel2 text-accent-on-panel2 hover:bg-accent/15 focus-visible:outline-accent-on-panel2 {over ? 'bg-accent/20 font-display text-[16px] font-semibold text-ink' : 'border-dashed'} {cell} {colAt[c]} {rowAt[r]}"
										onclick={() => { if (target) desk.place(target, { col: c, row: r }); picking = null; }}
									>
										{#if over}{targetName}{:else}<Icon name="crosshair" size={22} />{/if}
									</button>
								{/if}
							{/each}
						{/if}

					{/if}
				</div>
				<section class="mt-4 grid auto-cols-[20%] grid-flow-col overflow-x-auto overflow-y-hidden border border-dashed border-hair" aria-label="Found nearby" tabindex="-1" data-anchor="tray">
					<span class="sr-only">{desk.newcomers.length} waiting</span>
					{#each slots as f, i (f ? f.machine.id : `empty-${i}`)}
						<div class="relative flex flex-col {i ? 'border-l border-dashed border-hair' : ''}">
							<div class="relative grid aspect-[4/3]">
							{#if f}
								{@const m = f.machine}
								{@const s = shelf[f.state]}
								<div class="relative {cell}" data-state={f.state}>
									<Plate
										name={m.name}
										os={m.os}
										role="presentation"
										class="touch-none select-none {s.plate} {f.state === 'new' ? 'cursor-grab' : ''} {drag?.id === m.id ? 'opacity-40' : ''}"
										top={f.state === 'new' ? 'text-muted' : f.state === 'ignored' ? 'text-hair' : ''}
										onpointerdown={(e) => f.state === 'new' && trayDown(e, m.id)}
										onpointermove={move}
										onpointerup={up}
										onpointercancel={() => (drag = null)}
									>
										{#snippet corner()}<Ring kind={s.ring} size={14} class={f.state === 'ignored' ? 'text-muted' : ''} />{/snippet}
										<span class="sr-only">{m.os}, {f.state === 'new' ? 'waiting' : f.state}</span>
									</Plate>
									{#if target === m.id}<span class="brackets pointer-events-none absolute -inset-[6px]" aria-hidden="true"></span>{/if}
									<div class="absolute top-[calc(100%+5px)] left-1/2 flex -translate-x-1/2 gap-1">
										{#if f.state === 'new'}
											<button type="button" aria-label="Ignore {m.name}" class="group relative cmd size-7 px-0 text-muted hover:text-ink" onclick={() => { desk.ignore(m.id); if (picking === m.id) picking = null; }}>
												<Icon name="close" size={15} /><Tip text="Ignore" at="top" />
											</button>
											<button type="button" aria-label={picking === m.id ? 'Cancel' : `Place ${m.name}`} aria-pressed={picking === m.id} class="group relative cmd size-7 px-0 {picking === m.id ? 'border-accent bg-accent text-onaccent hover:border-(--accent-hover) hover:bg-(--accent-hover)' : 'border-ink hover:bg-panel2'}" onclick={() => (picking = picking === m.id ? null : m.id)}>
												<Icon name="arrow" size={15} class="-rotate-90" /><Tip text={picking === m.id ? 'Cancel' : 'Place'} at="top" />
											</button>
										{:else if f.state === 'ignored'}
											<button type="button" aria-label="Restore {m.name}" class="group relative cmd size-7 px-0 text-muted hover:text-ink" onclick={() => desk.restore(m.id)}>
												<Icon name="undo" size={15} /><Tip text="Restore" at="top" />
											</button>
										{:else}
											<button type="button" aria-label="Undo placing {m.name}" class="group relative cmd size-7 px-0 text-muted hover:text-ink" onclick={() => desk.undoPlace(m.id)}>
												<Icon name="undo" size={15} /><Tip text="Undo" at="top" />
											</button>
										{/if}
									</div>
								</div>
							{/if}
							</div>
							<span class="h-3"></span>
						</div>
					{/each}
				</section>
				{/if}
			</div>
		</div>

		<div class="stack h-7" data-anchor="hint">
			<p class="flex items-center gap-2 text-[14px] font-medium {hint === 'removed' ? '' : 'invisible'}">
				<Icon name="trash" size={18} /><span>{desk.removed?.name}</span><Icon name="arrow" size={14} class="text-muted" /><Icon name="nearby" size={18} class="text-muted" />
			</p>
			<!-- The other half of pairing is at the other computer: its user types this code there. -->
			<p class="flex items-center gap-2 text-[14px] font-medium {hint === 'waiting' ? '' : 'invisible'}" data-anchor="pairing-hint">
				<Icon name="link" size={18} /><span>Enter</span><span class="font-mono tabular-nums">{waiting?.code ? spaced(waiting.code) : ''}</span><span>on {waiting?.name}</span>
			</p>
			<span class="sr-only" role="status">{desk.removed ? `${desk.removed.name} is off the layout. It waits on the shelf below the board, where it can be placed again.` : waiting ? `Enter ${spaced(waiting.code ?? '')} on ${waiting.name} to pair.` : ''}</span>
		</div>
	</div>

	<div class="flex min-w-0 flex-col gap-6">
	<div class="relative flex flex-col gap-5 border border-ink bg-panel p-5 cut-br-18" data-anchor="inspector">
		<Marks at={['tl', 'tr', 'bl']} />
		{#if sel}
			<div style:view-transition-name={travel.words('inspector')} style:view-transition-class="words">
				<h3 class="truncate font-display text-[26px] leading-tight font-semibold">{sel.name}</h3>
				<p class="mt-1 flex items-center gap-2 font-mono text-[12px] text-muted"><Icon name={osIcon(sel.os)} size={15} /><span class="sr-only">{sel.os}</span>{far ? (secured ? sel.tail : '—') : sel.addr}</p>
				<p class="mt-1 flex items-center gap-2 font-mono text-[12px] {secured ? '' : 'text-muted'}">
					<Icon name="lock" size={15} /><span class="sr-only">Encryption:</span>{secured ? 'TLS 1.3 · ML-KEM' : '—'}
				</p>
				<!-- Why it does not move here: the computer whose user placed the other arranges the two. The line is kept for
				     every computer, so choosing another moves nothing. -->
				<p class="mt-1 flex items-center gap-2 font-mono text-[12px] text-muted {sel.arrangedOn || far ? '' : 'invisible'}" data-anchor="inspector-arranged">
					<Icon name="layout" size={15} /><span class="truncate">{far ? (desks.length > 1 ? `On ${desks.length} desks: ${desks.join(', ')}` : desks.length ? `On the ${desks[0]} desk` : 'On no desk') : `Arranged on ${sel.arrangedOn ? (desk.machines.find((x) => x.id === sel.arrangedOn)?.name ?? sel.name) : ''}`}</span>
				</p>
			</div>
			<div class="grid gap-2.5">
				{#if places}
					<!-- Remote Desktop to it, or in words why there is none. Three lines are kept, which the longest of them takes. -->
					<div class="h-[54px]" style:view-transition-name={travel.words('remote')} style:view-transition-class="words" data-anchor="inspector-remote">
						{#if note}<p class="text-[13px] leading-[18px] text-muted">{note}</p>{:else}<RemoteAction id={sel.id} look="line" />{/if}
					</div>
				{/if}
				<button type="button" aria-label={sel.arrangedOn || far ? 'End pairing' : 'Remove from layout'} class="group relative cmd cmd-line justify-self-end size-11 px-0 cut-br-9" disabled={sel.status === 'this'} onclick={() => removeAsk(sel)} data-anchor="inspector-remove">
					<Icon name="trash" size={20} /><Tip text={sel.arrangedOn || far ? 'End pairing' : 'Remove'} at="top" />
				</button>
			</div>
		{/if}
	</div>
	{#if places}<SidePanel />{/if}
	</div>
</div>
