<script lang="ts">
	import Marks from './Marks.svelte';
	import Option from './Option.svelte';
	import Icon, { type IconName } from './Icon.svelte';
	import { getDesk } from '../context';
	import { PORTS } from '../desk.svelte';
	import { asker } from './ask.svelte';
	import { toast } from './notice.svelte';

	const desk = getDesk();

	// Every control is its own action: a switch applies when it flips, a number when you leave its field. There is no Save.
	let s = $state({
		delay: 250,
		tap: 0,
		relative: false,
		lock: true,
		automaticUpdates: true,
	});
	type Settings = typeof s;
	type NumKey = { [K in keyof Settings]: Settings[K] extends number ? K : never }[keyof Settings];

	// A new port drops every connection for a moment, so it is the one change that asks first.
	async function setPort(auto: boolean, port = desk.manualPort) {
		if (auto === desk.portAuto && port === desk.manualPort) return true;
		const yes = await asker.ask({ icon: 'port', title: 'Change the port?', detail: 'Connected computers drop for a moment and come back on the new port.', yes: 'Change' });
		if (!yes) return false;
		desk.portAuto = auto;
		desk.manualPort = port;
		toast.show({ icon: 'port', parts: [auto ? 'Auto' : String(port)], say: `Port is now ${auto ? 'automatic' : port}.` });
		return true;
	}
</script>

{#snippet num(label: string, unit: string, key: NumKey)}
	<label class="flex flex-col gap-1.5">
		<span class="micro">{label}</span>
		<span class="flex">
			<input class="field border border-r-0 border-ink bg-panel" type="number" value={s[key]} onchange={(e) => (s[key] = +e.currentTarget.value)} />
			<span class="micro grid min-w-14 place-items-center border border-ink bg-panel2 px-2">{unit}</span>
		</span>
	</label>
{/snippet}

{#snippet group(icon: IconName, title: string)}
	<h3 class="flex items-center gap-2.5 font-display text-[18px] font-semibold"><Icon name={icon} size={22} />{title}</h3>
{/snippet}

{#snippet panel()}
	<Marks at={['tl', 'br', 'bl']} />
{/snippet}

<!-- Only what Burrow cannot settle by itself. Everything else just works and has no switch. -->
	<div class="grid content-start gap-5 lg:grid-cols-2">
		<div class="relative flex flex-col gap-5 border border-hair bg-panel p-5 cut-tr-14">
			{@render panel()}
			{@render group('port', 'Network')}
			<div class="flex flex-col gap-2">
				<div class="flex items-center gap-3">
					<span class="micro">Port</span>
					<div role="radiogroup" aria-label="Port" class="ml-auto flex border border-ink">
						{#each [[true, 'Auto'], [false, 'Manual']] as const as [auto, label] (label)}
							<button type="button" role="radio" aria-checked={desk.portAuto === auto} class="h-7 px-3 font-mono text-[12px] tracking-[.08em] uppercase {desk.portAuto === auto ? 'bg-plate text-onplate hover:bg-(--plate-hover)' : 'text-muted hover:bg-panel2 hover:text-ink'}" onclick={() => setPort(auto)}>{label}</button>
						{/each}
					</div>
				</div>
				<!-- Auto only says the range; which one is free is Burrow's business. Manual shows the field. Both take one place. -->
				<div class="stack">
					<div class="flex h-[38px] items-center gap-2 border border-faint px-3 font-mono text-[14px] text-muted {desk.portAuto ? '' : 'invisible'}" inert={!desk.portAuto} data-anchor="ports">
						<Icon name="port" size={16} />{PORTS[0]}–{PORTS[PORTS.length - 1]}
						<span class="sr-only">: Burrow takes a free one of these, and the other computer finds it by itself</span>
					</div>
					<div class="flex {desk.portAuto ? 'invisible' : ''}" inert={desk.portAuto}>
						<input aria-label="Port number" class="field border border-r-0 border-ink bg-panel" type="number" value={desk.manualPort} onchange={async (e) => { const el = e.currentTarget; if (!(await setPort(false, +el.value))) el.value = String(desk.manualPort); }} />
						<span class="micro grid min-w-14 place-items-center border border-ink bg-panel2 px-2" aria-hidden="true">TCP</span>
					</div>
				</div>
			</div>
		</div>

		<div class="relative flex flex-col gap-5 border border-hair bg-panel p-5 cut-tr-14">
			{@render panel()}
			{@render group('cursor', 'Switching screens')}
			<div class="grid gap-4 sm:grid-cols-2">
				{@render num('Wait at the edge', 'ms', 'delay')}
				{@render num('Double tap within', 'ms', 'tap')}
			</div>
			<Option bind:checked={s.relative} icon="cursor" title="Relative mouse movement" />
			<Option bind:checked={s.lock} icon="keycap" title="Scroll Lock keeps the cursor here" />
		</div>

		<div class="relative flex flex-col gap-5 border border-hair bg-panel p-5 cut-tr-14">
			{@render panel()}
			{@render group('clipboard', 'Clipboard')}
			<Option bind:checked={desk.clipboardShared} icon="clipboard" title="Share the clipboard" />
			<Option bind:checked={desk.clipboardTooBigNotice} icon="warn" title="Tell me when it is too big to share" disabled={!desk.clipboardShared} />
		</div>

		<div class="relative flex flex-col gap-5 border border-hair bg-panel p-5 cut-tr-14">
			{@render panel()}
			{@render group('shield', 'Updates')}
			<Option bind:checked={s.automaticUpdates} icon="down" title="Automatic updates" />
			<p class="text-sm text-muted">Updates from GitHub Releases restart Burrow immediately.</p>
		</div>
	</div>
