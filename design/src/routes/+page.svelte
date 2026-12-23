<script lang="ts">
	import PlaceMark from '../lib/components/PlaceMark.svelte';
	import AppWindow from '../lib/components/AppWindow.svelte';
	import DeskLine from '../lib/components/DeskLine.svelte';
	import Marks from '../lib/components/Marks.svelte';
	import Icon, { type IconName } from '../lib/components/Icon.svelte';
	import Ring, { type RingKind } from '../lib/components/Ring.svelte';
	import { Desk, type RemoteStatus, type Scene } from '../lib/desk.svelte';
	import { setDesk } from '../lib/context';
	import { travel } from '../lib/components/travel.svelte';

	// ?view=desk-settings opens a given screen and ?scene=outside a given state. The hash belongs to the router, which uses
	// it so the page also works from disk.
	const query = new URLSearchParams(typeof location === 'undefined' ? '' : location.search);
	const desk = setDesk(Desk.fromScene(query.get('scene') ?? '', query.get('view') ?? ''));

	// The states of places. A button with a state puts the sample back to its start; the others act on what is there.
	const scenes: { id: Scene; label: string; icon: IconName }[] = [
		{ id: 'office', label: '1 사무실', icon: 'place' },
		{ id: 'home', label: '2 집', icon: 'place' },
		{ id: 'outside', label: '3 밖', icon: 'place' },
		{ id: 'tailscale-off', label: '4 Tailscale 꺼짐', icon: 'tunnel' },
		{ id: 'tailscale-none', label: '4 Tailscale 없음', icon: 'tunnel' },
	];
	const remoteOff = { id: 'remote-off' as Scene, label: '7 원격 데스크톱 꺼짐', icon: 'remoteOff' as IconName };
	const off = $derived(Object.values(desk.remotes).some((r) => r !== 'on'));
	const scene = $derived<Scene>(desk.tailscale === 'off' ? 'tailscale-off' : desk.tailscale === 'none' ? 'tailscale-none' : desk.outside ? (off ? 'remote-off' : 'outside') : desk.placeId === 'home' ? 'home' : 'office');
	function show(id: Scene) {
		desk.show(id);
		desk.tab = 'layout';
	}
	// The network of the other place: this computer was carried there. It is always studio-mac that moves.
	function carry() {
		desk.lookFrom('studio');
		desk.tab = 'layout';
		void travel.to(desk, desk.network === 'home' ? 'office' : 'home');
	}
	function openRemote() {
		const chosen = desk.far(desk.selectedId) ? [desk.selectedId] : [];
		const id = [...chosen, ...desk.elsewhere.map((f) => f.machine.id), ...desk.machines.map((m) => m.id)].find((x) => desk.remote(x) === 'on');
		if (id) desk.openRemote(id);
	}
	// What the Burrow on the chosen computer says of Remote Desktop there. Only a linked Windows computer says anything.
	const says: { id: RemoteStatus; label: string }[] = [
		{ id: 'on', label: '켜짐' },
		{ id: 'off', label: '꺼짐' },
		{ id: 'heldOff', label: '정책으로 막힘' },
		{ id: 'noHost', label: 'Windows Home' },
	];
	const said = $derived(desk.remote(desk.selectedId));

	// For the demo only. Every computer shows the same board; looking from another one only moves the orange plate.
	// Control goes to whichever computer's own mouse is touched, which the second row stands in for.
	const lookFrom = [
		{ id: 'studio', label: 'studio-mac에서 보기' },
		{ id: 'desk', label: 'desk-pc에서 보기' },
	] as const;
	const handsOn = [
		{ id: 'studio', label: 'studio-mac 마우스 잡기' },
		{ id: 'desk', label: 'desk-pc 마우스 잡기' },
	] as const;

	// Symbols are learnt once and then recognised; words have to be read every time. Each symbol means one thing everywhere.
	const rings: [RingKind, string][] = [
		['this', '이 컴퓨터'],
		['live', '연결됨'],
		['offline', '꺼짐'],
		['new', '새로 찾음'],
		['empty', '빈자리'],
	];
	const symbols: [IconName, string][] = [
		['off', '꺼짐 · 꾹 눌러 켜기'],
		['power', '켜짐 · 꾹 눌러 끄기'],
		['layout', '책상 배치'],
		['nearby', '근처'],
		['settings', '설정'],
		['log', '기록'],
		['check', '저장'],
		['arrow', '놓기 · 연결'],
		['cursor', '조종 중'],
		['close', '무시 · 놓을 수 없음'],
		['undo', '되돌리기 · 되살리기'],
		['trash', '배치에서 빼기'],
		['wall', '벽'],
		['clipboard', '클립보드 공유'],
		['keycap', 'Scroll Lock 고정'],
		['shield', '믿는 컴퓨터'],
		['ask', '먼저 물어봄'],
		['lock', '암호화'],
		['pulse', '지연 · 디버그 창'],
		['place', '장소'],
		['tunnel', 'Tailscale로 닿음'],
		['remote', '원격 데스크톱'],
		['remoteOff', '원격 데스크톱 꺼짐 · 눌러 켜기'],
		['pencil', '이름 바꾸기'],
		['mac', 'macOS'],
		['windows', 'Windows'],
		['warn', '경고'],
	];

	const notes = [
		['선', '경계는 모두 1px 실선 하나입니다. 끊긴 것만 점선으로 그리고, 굵은 선은 이 컴퓨터를 두른 링 하나뿐입니다.'],
		['모서리', '버튼은 사각형입니다. 컨테이너의 깎인 모서리에 붙은 버튼만 같은 방향으로 깎습니다. 오른쪽 위면 오른쪽 위, 오른쪽 아래면 오른쪽 아래.'],
		['움직이지 않는 화면', '바뀌는 자리는 모든 상태를 한 칸에 겹쳐 두고 보이는 것만 바꿉니다. 버튼 글자, 상태 문구, 알림 띠, 탭 패널이 바뀌어도 주변이 밀리지 않습니다.'],
		['서버도 클라이언트도 없음', '모든 Burrow는 같습니다. 서로 연결할 때 핸드셰이크로 배치판 판 번호와 지금 누가 조종 중인지를 맞추고, 배치판은 모두가 같이 씁니다. 그래서 어느 컴퓨터에서 열어도 같은 판이 보이고, 주황 판만 "지금 보고 있는 이 컴퓨터"로 옮겨 갑니다. 조종은 실제로 마우스나 키보드를 만지는 컴퓨터가 하고, 화면 끝을 넘으면 어느 방향이든 넘어갑니다. 두 곳에서 동시에 움직이면 각자 자기 하드웨어가 이깁니다. 조종 중인 컴퓨터는 카드 모서리의 커서 기호와 툴바로 보여 줍니다.'],
		['기호', '글은 읽어야 하고 기호는 알아봅니다. 화면에는 기호만 두고 이름은 마우스를 올리거나 키보드로 옮겨 갔을 때 띄웁니다. 화면 읽기 프로그램은 같은 이름을 그대로 읽습니다. 한 기호는 어디서나 한 가지 뜻입니다.'],
		['암호화', '연결은 늘 암호화하고 끄는 스위치가 없습니다. 키 교환은 양자 내성 하이브리드(X25519 + ML-KEM)이고, 창 아래 줄은 TLS 버전 대신 그 방식을 보여 줍니다. 비용은 처음 연결할 때 1KB 남짓뿐입니다.'],
		['설정', '설정에는 Burrow가 스스로 정할 수 없는 것만 남깁니다. 포트, 화면 넘기기 감각, 클립보드 공유와 너무 클 때 알리기. 이 컴퓨터 보이기·믿는 컴퓨터 들이기·알아서 연결·이름으로 기억은 늘 그렇게 동작하므로 스위치가 없습니다. 저장 버튼도 없습니다. 스위치는 누르는 순간, 숫자는 칸을 떠날 때 적용되고, 연결이 끊기는 포트 변경만 한 번 묻습니다. 클립보드 용량도 Burrow가 정하고, 너무 커서 못 넘기면 받는 쪽에 알립니다. 이 알림만 끌 수 있습니다.'],
		['한눈에 볼 것', '툴바 오른쪽에는 연결 수, 조종 중인 컴퓨터, 지연, 쓰는 포트, 키 교환 방식만 둡니다. 칸마다 폭이 정해져 있어 숫자가 바뀌어도 켜기·끄기 버튼이 밀리지 않습니다. 지연은 배치판 연결선에도 붙고, 더 보고 싶으면 아래 줄의 파형 기호로 작은 디버그 창을 띄웁니다.'],
		['포트', '포트는 기본이 자동입니다. 화면에는 24800–24809 범위만 보이고, 그중 어느 포트가 비어 있는지는 Burrow가 알아서 고릅니다. 상대도 같은 범위를 하나씩 올려 가며 찾아오고, mDNS로 찾을 때는 포트가 서비스 정보에 실려 옵니다. 수동으로 정하면 찾아올 수 없으니, 주소로 연결할 때 포트 번호도 함께 적습니다.'],
		['판', '주황 판은 이 컴퓨터, 흰 판은 연결된 컴퓨터, 빗금 판은 꺼진 컴퓨터입니다. 서버라는 뜻의 색은 없습니다. 검은 판은 툴팁에만 씁니다.'],
		['찾은 컴퓨터', '새로 찾은 컴퓨터는 배치판 바로 아래 선반에 놓입니다. 선반은 배치판과 같은 다섯 열, 같은 칸입니다. 버튼은 무시와 놓기 둘뿐입니다. 놓기를 누르거나 카드를 끌면 배치판에서 빈칸은 주황으로 밝아지고, 찬 칸은 빗금이 쳐져 놓을 수 없음을 보여 줍니다. 무시한 카드는 회색 점선으로 남아 되살릴 수 있습니다.'],
		['짝 맺기', '선반의 컴퓨터를 책상에 놓으면 그 컴퓨터에 짝을 청하고, 카드에 여섯 자리 코드가 뜹니다. 그 컴퓨터 사용자가 코드를 치면 둘이 서로 믿고, 상대 책상에는 이 컴퓨터가 거울 자리(없으면 가장 가까운 빈칸)에 놓입니다. 코드는 네트워크로 가지 않습니다. 세 번 틀리거나 2분이 지나면 거절이고, 거절하면 카드는 선반으로 돌아가며 토스트로 알립니다. 배치는 놓은 쪽이 정하고, 놓인 쪽은 그 카드를 옮길 수 없어 끄는 순간 어디서 정하는지 알려 주며 짝 끊기만 할 수 있습니다. 어느 쪽에서 끊어도 둘 다 믿음을 거두고, 다시 짝을 맺으려면 새 코드가 필요합니다. 이 컴퓨터는 늘 가운데 칸입니다.'],
		['알림', '알림은 다섯 가지만: 근처에서 새 컴퓨터 찾음, 연결됨, 연결 끊김, 클립보드가 너무 커서 안 넘어옴, 상대가 짝을 끊음. 클립보드 알림은 붙여 넣어도 아무 일이 없는 까닭을 알려 주고, 되풀이될 수 있어 설정에서 끌 수 있다. 짝 요청은 알림이 아니라 대화창이고, 창이 활성이 아니면 OS 알림도 함께 뜬다. 커서가 넘어가는 건 자주 있는 일이라 알리지 않는다. 창이 활성이면 창 안 오른쪽 위, 아니면(다른 앱이 앞, 최소화, 트레이) OS 알림. OS 알림(macOS·Windows·Linux 모두)은 내용만 넣는다: 제목은 컴퓨터 이름, 본문은 한 줄. 모양은 OS가 그린다.'],
		['장소', '배치판은 장소마다 하나입니다. 장소에는 여러 네트워크를 묶을 수 있고 이름과 굴 표지는 사람이 고릅니다. 툴바가 어느 탭에서나 지금 장소를 보여 주고, 네트워크가 바뀌면 배치판이 저절로 바뀝니다. 이 컴퓨터는 제 칸에 그대로 있고 나머지가 배치판과 옆 패널 사이를 오가서 어디로 갔는지 보입니다. 네트워크는 공유기로 알아봅니다. Wi-Fi 이름은 권한 없이 읽을 수 없어 화면에 나오지 않습니다. 모르는 네트워크에서는 새 장소를 만들거나 기존 장소에 추가하기 전까지 공유하지 않습니다. 장소를 지워도 짝은 남습니다.'],
		['다른 곳의 컴퓨터', '다른 장소의 컴퓨터는 배치판이 아니라 옆 패널에, 제 장소 이름 아래에 둡니다. 점이 있는 링은 Tailscale로 연결됨이고 지연을 함께 보입니다. 점선 링은 연결이 없음이고 까닭을 글로 적습니다. 응답이 없거나, Tailscale이 꺼졌거나 없어서 닿지 않는 것입니다. 이 배치판의 컴퓨터가 지금 다른 곳에 있으면 칸은 빗금으로 남고, Tailscale로 닿는 동안 옆 패널에도 나옵니다. 노트북처럼 들고 다니는 컴퓨터는 여러 장소의 배치판에 설 수 있습니다. 밖에서는 자리가 서로 바뀝니다. 배치판 자리는 닿는 컴퓨터의 화면이 차지하고, 옆 패널에는 이 컴퓨터만 남습니다.'],
		['원격 데스크톱', '공유는 화면이 나란히 있을 때만 되고, 원격 데스크톱은 연결만 있으면 어디서든 됩니다. Windows에서 꺼져 있으면 같은 단추로 켭니다. 켜면 그 네트워크의 어떤 기기든 로그인을 시도할 수 있으니 먼저 묻습니다. 정책으로 막혔거나 Windows Home이면 상세 패널이 글로 알려 줍니다. 그 컴퓨터의 화면은 창 하나로 따로 뜹니다. 우리 조작은 모두 제목 줄에 있습니다. 닫기, 맞춤과 1:1, Ctrl+Alt+Del 보내기. 상대 화면 위에는 아무것도 덮지 않고, 처음 연 창에서 한 번만 키보드를 되찾는 키를 알려 줍니다. 창을 닫아도 그쪽 프로그램은 계속 돕니다.'],
		['꾹 누르기와 물어보기', '켜기·끄기 버튼은 전원 스위치처럼 상태를 보여 줍니다. 꺼져 있으면 흐린 O, 켜져 있으면 주황 바탕에 ⏻(O와 I를 합친 IEC 기호)입니다. 바꿀 때는 버튼을 꾹 누릅니다. 누르는 버튼 위에서는 커서가 링으로 바뀌고 0.8초 동안 차오르면 실행되며, 일찍 떼면 취소됩니다. 배치에서 빼기처럼 위험한 일은 대화창이 떠서 한 번 더 묻고, 처음 초점은 취소에 둡니다.'],
	];
</script>

<svelte:head>
	<title>Burrow 화면 개편 초안</title>
	<meta name="claude:search" content="Burrow 키보드·마우스 공유 앱의 화면 개편 목업 3안. 회색 바탕 위에 1px 실선, 45도로 깎은 모서리, 십자 표식, 노드 링, 검은 판으로 그린 HUD풍 인터페이스로, 버튼을 눌러도 레이아웃이 밀리지 않게 만들었다. 화면 배치를 끌어 옮기고 mDNS로 찾은 새 컴퓨터를 받아들이는 흐름을 눌러볼 수 있다." />
</svelte:head>

<main class="stock min-h-screen">
	<div class="mx-auto max-w-[1440px] px-[max(4vw,16px)] py-[clamp(28px,4vw,64px)]">
		<header class="mb-10 grid items-end gap-x-12 gap-y-6 lg:grid-cols-[auto_minmax(0,1fr)]">
			<div>
				<div class="micro mb-4">Burrow / interface draft 04 / symbols</div>
				<div class="inline-block border border-accent bg-accent px-6 pt-3 pb-2 cut-br-24">
					<span class="font-display text-[clamp(52px,7vw,88px)] leading-none font-bold tracking-[0.02em] text-onaccent">BURROW</span>
				</div>
				<div class="micro mt-4 flex flex-wrap items-center gap-3 text-ink!">
					<span>Keyboard</span><span class="h-px w-5 bg-ink"></span><span>Mouse</span><span class="h-[6px] w-10 bg-accent"></span><span>One desk</span>
				</div>
				<p class="mt-5 max-w-[54ch] text-[16px] text-muted">화면 개편 초안 4안. 글 대신 기호로 말합니다. 버튼을 눌러도 주변이 밀리지 않게 다시 짰고, 그 규칙을 브라우저 테스트로 지킵니다. 이름과 주소는 샘플입니다. <a href="#/lab" class="text-ink underline decoration-accent underline-offset-4">스위치 비교판 →</a> · <a href="#/tray" class="text-ink underline decoration-accent underline-offset-4">System tray →</a></p>
				<div class="mt-4 flex max-w-[690px] flex-wrap items-center gap-2" data-anchor="demo-places">
					<span class="micro mr-1">장소</span>
					{#snippet state(v: (typeof scenes)[number])}
						<button type="button" class="cmd cmd-line h-8 gap-1.5 px-3 text-[13px] {scene === v.id ? 'bg-plate text-onplate' : ''}" aria-pressed={scene === v.id} disabled={desk.between} onclick={() => show(v.id)}>{#if v.icon === 'place'}<PlaceMark size={14} mark={v.id === 'home' ? 'Ears' : v.id === 'office' ? 'Steps' : null} />{:else}<Icon name={v.icon} size={14} />{/if}{v.label}</button>
					{/snippet}
					{#each scenes as v (v.id)}{@render state(v)}{/each}
					<button type="button" class="cmd cmd-line h-8 gap-1.5 px-3 text-[13px]" disabled={desk.between} onclick={carry}><Icon name="arrow" size={14} />5 네트워크 바뀜</button>
					<button type="button" class="cmd cmd-line h-8 gap-1.5 px-3 text-[13px]" disabled={![...desk.machines, ...desk.elsewhere.map((f) => f.machine)].some((m) => desk.remote(m.id) === 'on')} onclick={openRemote}><Icon name="remote" size={14} />6 원격 데스크톱 창</button>
					{@render state(remoteOff)}
					<button type="button" class="cmd cmd-line h-8 gap-1.5 px-3 text-[13px]" disabled={desk.between || desk.away.includes('thinkpad') || !desk.machines.some((m) => m.id === 'thinkpad' && m.status !== 'this')} onclick={() => { desk.takeAway('thinkpad'); desk.select('thinkpad'); desk.tab = 'layout'; }}><Icon name="tunnel" size={14} />8 thinkpad를 들고 나감</button>
				</div>
				<div class="mt-2 flex flex-wrap items-center gap-2" data-anchor="demo-remote">
					<span class="micro mr-1">고른 컴퓨터의 원격 데스크톱</span>
					{#each says as v (v.id)}
						<button type="button" class="cmd cmd-line h-8 px-3 text-[13px] {said === v.id ? 'bg-plate text-onplate' : ''}" aria-pressed={said === v.id} disabled={said === 'unknown' || said === 'never'} onclick={() => desk.remoteSays(desk.selectedId, v.id)}>{v.label}</button>
					{/each}
				</div>
				<div class="mt-2 flex flex-wrap items-center gap-2" data-anchor="demo">
					<span class="micro mr-1">시연</span>
					{#each lookFrom as v (v.id)}
						<button type="button" class="cmd cmd-line h-8 px-3 text-[13px] {desk.meId === v.id ? 'bg-plate text-onplate' : ''}" aria-pressed={desk.meId === v.id} disabled={!desk.machines.some((m) => m.id === v.id && m.status !== 'offline')} onclick={() => { desk.lookFrom(v.id); desk.tab = 'layout'; }}>{v.label}</button>
					{/each}
					<span class="mx-1 h-5 w-px bg-hair"></span>
					{#each handsOn as v (v.id)}
						<button type="button" class="cmd cmd-line h-8 gap-1.5 px-3 text-[13px] {desk.leadId === v.id ? 'bg-plate text-onplate' : ''}" aria-pressed={desk.leadId === v.id} disabled={desk.outside || !desk.machines.some((m) => m.id === v.id && m.status !== 'offline')} onclick={() => desk.takeControl(v.id)}><Icon name="cursor" size={14} />{v.label}</button>
					{/each}
				</div>
				<!-- News from outside, the only things the window announces. Each button does what the network would. -->
				<div class="mt-2 flex flex-wrap items-center gap-2" data-anchor="demo-news">
					<span class="micro mr-1">알림</span>
					<button type="button" class="cmd cmd-line h-8 gap-1.5 px-3 text-[13px]" disabled={desk.outside || desk.between} onclick={() => desk.discover()}><Icon name="nearby" size={14} />근처에서 발견</button>
					<button type="button" class="cmd cmd-line h-8 gap-1.5 px-3 text-[13px]" disabled={desk.machines.find((m) => m.id === 'thinkpad')?.status !== 'offline'} onclick={() => desk.linkUp('thinkpad')}><Ring kind="live" size={14} />연결됨</button>
					<button type="button" class="cmd cmd-line h-8 gap-1.5 px-3 text-[13px]" disabled={desk.machines.find((m) => m.id === 'desk')?.status !== 'connected'} onclick={() => desk.linkDown('desk')}><Ring kind="offline" size={14} />연결 끊김</button>
					<button type="button" class="cmd cmd-line h-8 gap-1.5 px-3 text-[13px]" disabled={desk.machines.find((m) => m.id === 'desk')?.status !== 'connected'} onclick={() => desk.clipboardTooBig('desk')}><Icon name="clipboard" size={14} />클립보드 너무 큼</button>
					<button type="button" class="cmd cmd-line h-8 gap-1.5 px-3 text-[13px]" disabled={!desk.machines.some((m) => m.id === 'thinkpad')} onclick={() => desk.pairingEnded('thinkpad')}><Ring kind="offline" size={14} />thinkpad가 짝 끊음</button>
				</div>
				<!-- Pairing: what the other computer's user does there. Each button stands in for that computer. -->
				<div class="mt-2 flex flex-wrap items-center gap-2" data-anchor="demo-pairing">
					<span class="micro mr-1">짝</span>
					<button type="button" class="cmd cmd-line h-8 gap-1.5 px-3 text-[13px]" disabled={!!desk.pairing || desk.outside || desk.between || desk.machines.some((m) => m.id === 'pi')} onclick={() => desk.askPairing()}><Icon name="link" size={14} />pi-zero가 짝 요청 · 코드 {desk.pairingCode()}</button>
					<button type="button" class="cmd cmd-line h-8 gap-1.5 px-3 text-[13px]" disabled={!desk.machines.some((m) => m.status === 'waiting')} onclick={() => { const w = desk.machines.find((m) => m.status === 'waiting'); if (w) desk.accepted(w.id); }}><Icon name="check" size={14} />놓은 컴퓨터가 코드 입력</button>
					<button type="button" class="cmd cmd-line h-8 gap-1.5 px-3 text-[13px]" disabled={!desk.machines.some((m) => m.status === 'waiting')} onclick={() => { const w = desk.machines.find((m) => m.status === 'waiting'); if (w) desk.declinedBy(w.id); }}><Icon name="close" size={14} />놓은 컴퓨터가 거절</button>
				</div>
			</div>
			<DeskLine />
		</header>

		<AppWindow />

		<section class="relative mt-12 border border-hair bg-panel p-6 cut-tr-16" data-anchor="legend" aria-labelledby="legend-title">
			<Marks at={['tl', 'br', 'bl']} />
			<div class="flex items-center gap-3">
				<span class="h-[5px] w-7 bg-accent"></span>
				<h2 id="legend-title" class="micro">기호표</h2>
			</div>
			<div class="mt-5 grid gap-x-10 gap-y-6 lg:grid-cols-[auto_minmax(0,1fr)]">
				<ul class="grid content-start gap-3">
					{#each rings as [k, label] (k)}
						<li class="flex items-center gap-3 text-[14px]"><Ring kind={k} size={24} /><span>{label}</span></li>
					{/each}
				</ul>
				<ul class="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] content-start gap-x-4 gap-y-3 border-hair lg:border-l lg:pl-10">
					{#each symbols as [name, label] (name)}
						<li class="flex items-center gap-3 text-[14px]">{#if name === 'place'}<PlaceMark mark="Ears" size={22} />{:else}<Icon {name} size={22} />{/if}<span class="text-muted">{label}</span></li>
					{/each}
				</ul>
			</div>
		</section>

		<section class="mt-5 grid gap-5 sm:grid-cols-2 lg:grid-cols-3" data-anchor="notes">
			{#each notes as [title, body], i (title)}
				<div class="relative border border-hair bg-panel p-5 cut-tr-14">
					<Marks at={['tl', 'br', 'bl']} />
					<div class="flex items-center gap-3">
						<span class="h-[5px] w-7 bg-accent"></span>
						<span class="micro">N-{String(i + 1).padStart(2, '0')}</span>
					</div>
					<h2 class="mt-3 text-[17px] font-semibold">{title}</h2>
					<p class="mt-1.5 text-[14px] leading-[1.65] text-muted">{body}</p>
				</div>
			{/each}
		</section>
	</div>
</main>
