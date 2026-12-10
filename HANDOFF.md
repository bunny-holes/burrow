# Burrow HANDOFF — 2026-12-10

다음 세션은 이 파일부터 읽는다. 규칙은 `AGENTS.md`(모든 작업)와 `design/UI.md`(`burrow-ui` 작업), 할 일은 `design/PLAN.md`, 이유는 `design/ARCHITECTURE.md`에 있다. 이 파일은 작업이 어디까지 왔는지만 적는다.

## 목표와 결정

- Burrow 2.0은 Deskflow와 갈라선 새 Rust 앱이다. GPL-3.0-or-later, 프로세스 하나, `next` 브랜치에서 만든다.
- 네 원칙을 따른다: 클린 아키텍처, 헥사고날, FSD 2.1, 클린 코드. 원칙마다 맡는 곳과 검사가 `AGENTS.md` 첫 표에 있다.
- 규칙은 둘로 나눴다. `AGENTS.md`는 매 세션 읽는 것(고리, 코어 루프, 포트, 클린 코드, 검사)만, `design/UI.md`는 UI 작업 때 읽는 것(레이어, 역할, 배치 사다리, 상태 거주지, UI 테스트)이다.
- 적대적 검토로 덜어 낸 것: 기한 있는 예외 파일과 그 규칙(위반을 남겨야 할 때 사람이 정하고 그때 만든다), `@x`·작은 슬라이스의 기계 검사, 크레이트마다 바깥 의존 허용 목록(domain·app만 남김), `missing_docs` 계열 린트, 공유 View마다 테스트 네 개.
- 넣은 것: 코어 루프의 모양(`update` 서명, 효과 버퍼 재사용, `Changed`일 때만 `Presenter`), 패닉과 종료, 네트워크 신뢰 경계와 mDNS 정리, ALPN 버전, 입력 안전(눌린 키 떼기, 탈출 키), 저장(설정과 신원 분리, 원자적 쓰기), OS 권한, 로그.
- 앱 번들 ID는 `io.github.bunny-holes.burrow`, 선반 상한은 64대(2026-12-09 정함). 디버그 빌드는 다른 앱으로 `io.github.bunny-holes.burrow.dev`, 이름 "Burrow Dev"(1.x·릴리스와 권한·알림 설정이 섞이지 않게). 앱 아이콘은 시안의 로고를 밝은 색으로(2026-12-10 정함).
- GPUI는 crates.io의 판을 정확히 묶는다(`=0.3.0`, 2026-12-10 정함). 올리는 법은 `ARCHITECTURE.md` §4.
- 앱은 시안대로 보인다(2026-12-10 정함). 1단계까지의 앱은 제목 줄과 선반뿐이라(선반은 제목 줄 바로 아래 창 너비로) 시안과 전혀 달라 보였다. 그래서 시안의 창 전체를 기능보다 먼저 옮기고, 아직 없는 사실은 빈 상태로, 아직 없는 동작의 컨트롤은 그리기만 한다. 지어낸 데이터와 가짜 동작은 없다(`AGENTS.md`, `design/UI.md` "Porting the draft").
- 저장소는 포크 관계를 끊었다(2026-12-09, GitHub API에서 `fork: false`). 1.x 릴리스, `v1.*` 태그, `main`은 그대로다.
- 마우스·키보드를 써 볼 수 있게 하는 것(2단계 연결, 3단계 마우스·키보드)을 먼저 한다(2026-12-10 정함). 화면은 시안대로 다 옮겼으니, Linux의 동작 줄이기와 `PermissionNeeded` 같은 다듬기는 그 뒤로 미룬다.
- 알림은 넷뿐이다: 근처에서 찾음, 연결됨, 끊김, 클립보드가 너무 커서 안 넘어옴. 넷째만 설정에서 끌 수 있다(기본 켬). 창이 활성이면 창 안, 아니면 OS 알림(내용만). 커서가 넘어가는 것은 알리지 않는다.

## 끝난 것

- 이번 커밋: 2f3 연결 알림. 배치판에 놓은 컴퓨터와의 연결이 하나도 없다가 처음 서면(`Arrival::Kept`) "연결됨"을, 남겨 둔 연결이 닫히면 "연결 끊김"을 알린다(`update::announce_on_desk`, `Desk::find`). 연결을 다른 것으로 바꾸는 것(Replaces), 남는 연결(Surplus), 놓지 않은 컴퓨터(믿지 않은 연결), 놓기·되돌리기(사용자가 한 일), 시작 5초 안은 알리지 않는다. 끊김은 다시 걸기 전에 알린다(`Notify` 다음 `Connect`). 창 안 알림 카드는 종류마다 고리(live·offline)와 줄이 바뀌고, 화살표는 새 컴퓨터에만 그리며 다른 종류에서는 자리만 남긴다. 누르면 Desk 화면이 열린다(`ShowDesk`). 시안은 그 카드도 고르지만 배치판 고르기가 아직 없다. OS 배너는 본문 "Connected."·"Disconnected.", 태그 `connected:<id>`·`disconnected:<id>`이고, 누르면 창이 앞으로 오고 Desk 화면이 열린다. 테스트 8개(`tests/connection_notices.rs`), gpui 테스트 4개, Library 이야기 `notice-connected`·`notice-disconnected`와 ui-compare 짝(밝음·어둠에서 시안과 같다).
- `5f79ef64` 2f2b 이웃 연결선. 누가 누구와 이웃인지는 domain 규칙이다: `Desk::joins`가 컴퓨터마다 오른쪽, 그다음 아래 이웃을 `Join`(필드 비공개, `from`·`toward`·`to`, 3단계에서 커서가 넘어갈 가장자리의 바탕)으로 준다(proptest: 모든 이웃 쌍이 한 번씩). 스냅숏 `joins`의 `DeskJoin.live`는 두 끝이 모두 오프라인이 아닐 때이고(app이 정한다), UI는 `JoinLook::Live { latency_ms: None }`·`Down`으로 옮긴다(지연은 2h). UI의 `Toward`는 domain의 것으로 바꿨다. `Snapshot`이 커져 UI 채널의 `ToUi::Snapshot`은 `Box`에 담는다(`large_enum_variant`).
- `ad47f115` 2f2a 창에서 놓기. 선반의 놓기 ↑를 누르면 고르는 중이 되고(`DeskScreen.picking`, 화면 모습이라 코어에 보내지 않는다), 단추는 accent로 채워져 "Cancel"이라 하고, 카드에 괄호가 선다. 배치판은 15칸마다 답한다: 빈 칸은 점선 accent 테두리와 조준 아이콘(누르면 `Msg::Place`, Tab·Enter로도), 찬 칸은 빗금이고 포인터가 오면 어두운 막과 X(`Theme::VEIL`·`ON_VEIL`, `draw::hatch_lines`). 다시 누르기, Escape(전역 `Cancel` 액션 → `Root::cancel`), 그 컴퓨터 무시하기, 스냅숏에서 그 컴퓨터가 새 카드가 아니게 되면 고르기가 끝난다. 놓은 카드의 되돌리기 ↶는 `Msg::UndoPlace`. 선반 단추는 이제 모두 동작한다. 괄호(`brackets`)는 `card_face`로 옮겨 배치판·선반 카드가 같이 쓴다. Library 이야기 `board-picking`, `board-picking-taken`, `shelf-picking`과 ui-compare의 짝 셋(밝음·어둠에서 시안과 같다).
- `a707f747` 2f1 배치판에 놓기와 되돌리기(코어). 코어가 선반의 새 컴퓨터를 배치판 빈 칸에 놓고(`Msg::Place { computer, cell }`) 되돌린다(`Msg::UndoPlace`). 규칙은 domain에 있다: `Desk::place`는 이미 있는 컴퓨터와 차지된 칸을 거절하고, `Desk::remove`는 이 컴퓨터를 빼지 않는다(proptest: 한 칸에 둘, 한 컴퓨터 둘이 없다). 놓였는지는 `Desk`만 알고, 선반은 `&Desk`를 받아 `Standing::Placed`를 낸다(`Shelf::computers`, `Shelf::find`, `Shelf::waiting`은 지웠다). 놓은 컴퓨터는 무시할 수 없고, 계속 건다. 스냅숏 `desk`는 `OnDesk { computer, cell, status }`이고 `ComputerStatus`는 이 컴퓨터·연결됨·오프라인이다: 연결됨은 놓은(믿은) 컴퓨터와 연결이 서 있을 때만이고, 놓지 않은 컴퓨터와의 연결은 기다린다. 놓은 컴퓨터가 떠났다 돌아와도 "근처에서 찾음"을 알리지 않는다. UI는 값만 옮긴다(`CardLook::Connected`, `ShelfCardLook::Placed`의 `expect(dead_code)`를 지움). 테스트 11개(`tests/placing.rs`)와 domain·UI 테스트.
- `31b794ec` 2e4 끊긴 연결 다시 걸기. 남겨 둔 연결이 끊겼는데 그 컴퓨터가 아직 선반에서 기다리면(무시하지 않음) 곧바로 다시 건다(`connection_closed`). 놓아준 연결(Replaces·Surplus)의 닫힘에는 걸지 않는다(`Connections::close`가 남겨 둔 것만 `Ended`를 돌려준다). 선 지 5초(`STEADY`)가 안 되어 끊긴 연결은 다시 걸지 않는다: 받자마자 닫는 상대가 이 컴퓨터를 끝없이 걸게 하지 못하게. 그래서 `Standing`이 선 때(`since`, `update`의 `now`)를 안다. 테스트 5개(`tests/dialing.rs`).
- `b2337952` 2e3 실제 어댑터로 두 컴퓨터, 끌 때 인사. `QuicTransport`를 버릴 때(Drop) `stop`이 닫은 endpoint의 `wait_idle()`을 1초(`FAREWELL`) 안에서 기다린다(`Handle::block_on`, tokio `time`). 런타임 안에서 버려지면 기다리지 않는다. `stop`은 그대로 바로 돌아온다. 기다림이 없으면 상대는 5초 조용함 뒤에야 끊김을 알았다: 새 ignore 테스트(버린 뒤 곧바로 런타임을 끄고, 상대가 3초 안에 `Closed`를 듣는다)가 기다림을 뺀 채로는 5번 모두 실패했다. bin 패키지에 실제 어댑터(`MdnsDiscovery`, `QuicTransport`)로 코어 둘을 한 프로세스에 돌리는 ignore 테스트 `crates/burrow/tests/two_computers.rs`를 두었다(testkit은 bin의 dev-dependency). 창 없이 서로 찾아 양자 내성 연결 하나를 남기고, 이 Mac에서 3초쯤 걸린다.
- `4a4c3efe` 2e2 찾은 컴퓨터에 알아서 건다. 선반에 새로 온 컴퓨터(`Heard::Added`·`Updated`, 무시한 것은 빼고, 되돌리면 그때)에 코어가 `Effect::Connect(SocketAddr)`로 건다(`run`이 `Transport::connect`로). 이미 그 지문과 선 연결이 있거나(`Connections::is_connected_to`, `ComputerId::from_fingerprint`로 맞춘다) 거는 중이면 걸지 않는다. 한 컴퓨터에는 한 번에 한 주소만 건다(`dialing::Dialing`): 같은 쪽에서 동시에 건 둘은 두 컴퓨터에서 서는 순서가 달라 서로 다른 것을 남기고 둘 다 닫을 수 있어서다. 순서는 `Nearby::addresses_to_dial`(도메인): IPv4 먼저, 그다음 IPv6, 링크 로컬 IPv6(mDNS가 범위를 버린다)·미지정·멀티캐스트는 뺀다. 닿지 않으면(`Unreachable`) 다음 주소, 서면(건 쪽의 `Connected`, 건 주소로 맞춘다) 걸기가 끝나고, 컴퓨터가 떠나면 걸기를 잊는다. `Shelf::waiting`. 포트 문서: 건 쪽은 자기가 건 주소를 듣는다(계약이 이미 확인). testkit: `build::computer_with_fingerprint(n, name)`, `build::nearby`의 포트는 24809(테스트 `Wire`에서 아무도 듣지 않아 코어가 자기에게 걸지 않는다). 테스트: 걸기 8개(`tests/dialing.rs`), 같은 네트워크와 `Wire`의 코어 둘이 서로 걸고 연결 하나를 남기는 run 테스트.
- `9bfc46da`, `fe7c2733` 2e1 근처에 지문과 실제 포트를 알린다. 이 컴퓨터의 `ComputerId`는 이제 지문을 소문자 16진수 64글자로 쓴 것이다(`ComputerId::from_fingerprint`). bin은 신원을 만든 뒤 그 지문으로 이 컴퓨터를 만들고, getrandom을 뺐다. mDNS SRV에 실제로 듣는 포트를 싣고(`ADVERTISED_PORT`를 지웠다), 들은 레코드의 SRV 포트를 `Nearby.port`(`PortNumber`)에 담는다. 포트가 0인 레코드는 버린다. 코어는 시작할 때 듣기만 하고(`Effect::Listen`), `Msg::Listening(port)`이 와야 근처에 알리고 찾는다(`Effect::StartDiscovery { this_computer, port }`, `Discovery::start`가 포트를 받는다). 듣지 못하면 알리지도 찾지도 않고 `DiscoveryStatus`는 `Off`로 남는다. testkit: `build::port(n)`, `build::nearby`는 포트 24800, `FakeDiscovery`가 알린 포트를 담는다. Discovery 계약은 들은 포트가 알린 포트인지도 본다(가짜와 실제 mDNS). 테스트: 듣기 전에는 알리지 않음, 듣지 못하면 알리지 않음, 같은 네트워크와 `Wire`의 코어 둘이 서로를 선반에서 상대가 듣는 포트로 찾음.
- `767c2f86` 2d 코어가 연결을 안다. `Ports`에 `transport`가 생겼고, 코어는 시작할 때 자동 범위(`PortRange::AUTO`)에서 듣고(`Effect::Listen`, 답은 `Msg::Listening`·`ListeningFailed`), 연결 이벤트를 `Msg::Connected`·`Unreachable`·`ConnectionClosed`로 받는다. `connections::Connections`가 컴퓨터마다 연결 하나를 지킨다: 같은 지문과 둘이면 작은 지문이 건 것을 남기고(`Fingerprint`에 `Ord`) 나머지는 `Effect::CloseConnection`으로 닫는다. 같은 쪽에서 건 둘이면 먼저 선 것, 자기 자신과의 연결은 닫는다. 키 교환은 로그에 남기고 고전이면 경고한다. 끌 때 듣기를 멈춘다(`StopListening`). 스냅숏에 `listening`(`ListeningStatus`)과 `connections`가 생겼다(화면은 아직 그리지 않는다). `State::new`가 이 컴퓨터의 지문을 받는다. bin은 tokio 런타임(스레드 이름 "net")과 켤 때마다 새 `Identity`로 `QuicTransport`를 이어 실제로 UDP 24800–24809에서 듣는다. 아직 아무 컴퓨터에도 걸지 않는다. testkit: `build::fingerprint(n)`, `RecordingPresenter::wait_for`(Condvar, 여러 코어를 한 테스트에서). 테스트: `update` 12개(`tests/connections.rs`), `Wire`에서 코어 둘이 포트를 나누고 두 번 건 컴퓨터를 연결 하나로 지키는 run 테스트 2개.
- `a811f8fd` 2c 연결 하나 닫기, 건 쪽, 메모리 가짜. `Transport`에 `close(ConnectionId)`(양쪽 모두 `Closed`를 받는다, 이 컴퓨터도)와 `Event::Connected`의 `direction: Direction`(`Dialed`·`Accepted`)을 더했다. 두 컴퓨터가 서로 동시에 걸어 생긴 두 연결 가운데 같은 것을 따로 골라 남기려면 누가 걸었는지를 알아야 하고, 남기지 않은 것은 닫아야 해서다(2d). `QuicTransport`는 서 있는 연결의 표로 닫고(코드 2 "let go"), 연결 번호를 다시 시작해도 되돌리지 않는다. testkit에 `Wire`와 `FakeTransport`를 두었다: 포트로만 서로 닿고, 이벤트는 부른 스레드에서 바로 나가며, 키 교환은 늘 양자 내성이다. Transport 계약은 9개(건 쪽 확인, 닫으면 양쪽이 끝남, 모르는 연결 닫기)가 되어 가짜(보통 테스트)와 실제 어댑터(ignore) 둘 다 돈다.
- `e80ae016`, `fec1240b` 2b `Transport` 포트와 QUIC 어댑터. `burrow_app::port::transport`에 포트를 두었다: `start(PortRange, Sink) -> PortNumber`, `connect(SocketAddr)`, `stop()`, 이벤트 `Connected { connection, peer, address }`·`Unreachable { address, reason }`·`Closed { connection }`, 오류 `NoFreePort`·`Failed`. `Peer`와 `KeyExchange`는 burrow-net에서 포트로 옮겼다(이름 하나에 타입 하나). 도메인에 `PortNumber`(0이 아님)와 `PortRange`(`AUTO` = 24800–24809)를 더했다. burrow-net의 `QuicTransport`는 이중 스택 UDP 소켓 하나(socket2로 `IPV6_V6ONLY`를 끔, IPv6가 없는 컴퓨터는 IPv4로)로 범위의 첫 빈 포트에서 듣고 걸며, 핸드셰이크가 끝나면 상대의 지문, 실제로 협상된 키 교환, 주소(IPv4는 IPv4로)를 알리고, 끊기면 알린다. keep-alive 1초, 5초 조용하면 끊김(아무도 듣지 않는 주소로 건 것도 5초 뒤 `Unreachable`). `stop` 뒤에는 이벤트를 보내지 않는다. tokio `Handle`은 만드는 쪽이 준다. 새 의존 quinn 0.11.12(기본 기능 끔: ring 없음), quinn-proto 0.11.19(키 교환 읽기용 기능만), tokio 1.54(`rt`), socket2 0.6. testkit에 Transport 계약 7개(`contract::transport`)를 두고 실제 어댑터로 loopback에서 돌린다(ignore). 어댑터만의 ignore 테스트 셋(IPv6로 걸기, 남이 쥔 포트 건너뛰기, 다 찬 범위).
- `80ec6651` 2a 양자 내성 TLS로 서로를 지문으로 알아보기. 새 어댑터 크레이트 `burrow-net`에 연결의 TLS 부분을 만들었다: 켤 때마다 새로 만드는 자체 서명 인증서(`Identity`, rcgen, ECDSA P-384, 저장은 2f), 지문(도메인의 `Fingerprint`: 인증서 공개 키 SPKI의 SHA-256), rustls 설정(TLS 1.3만, 키 교환은 X25519MLKEM768 먼저이고 못 하는 상대와는 X25519, ALPN `burrow/1`, 양쪽 모두 인증서를 낸다), 끝난 핸드셰이크에서 상대의 지문과 키 교환 방식(`Peer`, `KeyExchange::PostQuantum`·`Classic`) 읽기. 인증서는 읽히기만 하면 받고(체인·이름·기한을 보지 않음, 믿음은 코어가 지문으로 정한다) 서명은 늘 확인한다. 신원의 `Debug`는 키를 찍지 않는다. 새 의존 rustls 0.23.48(`aws_lc_rs`), aws-lc-rs 1.19, rustls-webpki 0.103.17, rcgen 0.14.12(`aws_lc_rs`). 소켓 없이 메모리 안 핸드셰이크로 테스트 8개(지문, 서로의 지문, 양자 내성, 고전으로 내려감, 다른 버전, 인증서 없음, 남의 키를 건 인증서, 키를 찍지 않음).
- `e74a6d08` U9a 시스템의 동작 줄이기를 따른다(macOS, Windows). GPUI는 OS 설정을 `App::reduce_motion`에 넣지 않아서, `app::motion::follow_reduced_motion`이 데스크 창과 Library 창을 열 때와 창이 활성이 될 때마다 읽어 넣는다(설정은 다른 앱에서 바꾸니 돌아올 때 다시 본다). macOS는 `NSWorkspace.accessibilityDisplayShouldReduceMotion`(objc2), Windows는 "애니메이션 효과"(`SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION)`, 새 의존 `windows` 0.62: GPUI가 이미 빌드하는 판)를 읽는다. 읽지 못하면 움직임은 그대로다. Linux는 아직 읽지 않는다. 테스트 빌드에서는 OS를 읽지 않는다. 테스트 4개(가짜 읽기로 셋, OS를 부르는 ignore 하나: CI의 Windows에서 돈다).
- `9da3e02b` U8b 꾹 누르기 커서의 모양과 새 고리의 sweep. 새 고리(`shared::draw::NewRing`)의 바깥 원이 시안처럼 2초마다 0.35배에서 1.25배로 커지며 사라진다(CSS `ease-out`을 `motion::ease_out`으로 풀고, 선 두께도 함께 커진다). 줄인 움직임에서는 GPUI가 반복 애니메이션을 시작 모습으로 멈추므로 애니메이션을 빼고 시안처럼 제 크기·불투명하게 그린다. 선반 카드와 알림 카드가 쓴다. `app::window::HoldCursorView`가 시안의 꾹 누르기 커서를 그린다: 48px, panel 70% 바탕과 ink 1.5px 선, 12시에서 시계방향으로 차는 accent 4px 호, 가운데 점. 차는 몫은 값(`held`)으로 받고, 포인터 따라가기와 채움 애니메이션은 시작 단추를 이을 때 한다. 그때까지 Library만 그리므로 디버그 빌드에만 있다. Library에 `hold-cursor`·`hold-cursor-held`를, 시안 짝으로 `hold-cursor`와 `notice`(알림 카드, 시안의 "근처에서 발견"을 눌러 찍음)를 더했다. Library 그림은 시안 그림처럼 줄인 움직임으로 그린다. 알림 카드 제목의 글줄 높이를 시안의 `leading-tight`(21.25)로 고쳤다(둘째 줄이 1.27px 위에 있었다). 테스트 7개.
- `918ed1c4` U8a 토스트와 묻는 창의 모양. `shared::ui`에 시안의 `Toast`(plate 판, 오른쪽 아래 9px 깎임, accent 아이콘 상자 32, mono 14px 조각과 그 사이 구분선, 그림자, 화면 읽기에는 `Role::Status`로 문장)와 `AskDialog`(`Question`: 아이콘, 제목, 설명, 예 단추의 말. 400px, ink 선, 오른쪽 아래 18px 깎임, accent 아이콘 상자 48, Chakra Petch 20px 제목, Inter Tight 400 14px 설명, Cancel과 예 단추는 시안의 `.cmd`: Inter Tight 600 14px, 높이 36, 예 단추는 9px 깎임)를 그렸다. 새 토큰 `deep_shadow`(0.35), 글꼴 Inter Tight 400·600. 띄우는 동작이 아직 없어 앱에는 나오지 않고 두 모듈은 디버그 빌드에만 있다. 단추는 그리기만 한다. Library에 `toast`(포트 Auto), `ask`(포트 바꾸기), `ask-remove`를 더했고, 시안 짝은 `ask`와 `toast`다(밝음·어둠에서 같다). 테스트는 macOS의 실제 글자로 잰 묻는 창 크기를 포함해 View마다 몇 개씩이다.
- `9849bdbb` U7b 디버그 창을 앱의 두 번째 창으로. 발밑 단추를 누르면(포인터, Tab과 Enter·Space) 디버그 창이 작은 맨 위 창(`WindowKind::Floating`)으로 열리고, 다시 누르거나 창의 닫기 단추를 누르거나 데스크 창이 닫히면 닫힌다. 처음 자리는 데스크 창이 있는 화면의 쓸 수 있는 곳 오른쪽 아래에서 24px 안이고, 포커스를 가져가지 않는다. 머리 줄이 손잡이라 끌어 옮기고(포인터가 오면 panel2, 잡는 손 커서), 닫기 단추는 손잡이 밖 형제라 눌러도 끌지 않는다. 열려 있는지는 탭처럼 `app` 층(`Root`)의 상태이고 코어는 모른다(`DebugWindowState`: 닫힘·여는 중·열림, 창이 스스로 닫히면 `observe_release`로 안다). 발밑 단추는 열렸을 때 accent, 아니면 muted에 포인터가 오면 ink, 포인터나 키보드 포커스에 위 툴팁 "Debug window", 키보드 포커스에 링. macOS에서 `chrome::floating`이 틀을 떼고 그림자는 두며, 패널이 다른 앱이 앞에 있을 때 숨지 않게 한다(`setHidesOnDeactivate: NO`). 창 높이는 내용에서 계산한다(`debug_window_size`, 빈 상태 243). 코어가 아직 주지 않으니 창은 빈 상태다. `pages::debug`는 이제 릴리스에도 있다. Library에 `window-debug-open`(눌린 발밑 단추)을 더했다. 시안에서는 디버그 창이 발밑 줄을 덮어 짝이 없어 눈으로 봤다. 테스트는 12개다: 창 7, View 4, 자리 1.
- `70ab9e97` U7a 발밑 줄과 디버그 창의 모양. 창의 발밑 줄에 시안의 디버그 단추(pulse 16, muted, 28px, x 40)와, 시안의 "Draft 04" 자리에 앱 버전(`CARGO_PKG_VERSION`, micro라서 대문자)을 그렸다. 디버그 단추는 그리기만 한다. 새 슬라이스 `pages::debug`의 `DebugView`가 시안의 디버그 창(320px, ink 선, 오른쪽 위 14px 깎임)을 그린다: 머리 줄(pulse, "Debug", 닫기), 컴퓨터 줄(고리, 이름, 최근 왕복 시간 파형 96×20, 지연), 사실 일곱(tls, port, mdns, rev, ctl, clip, fp와 지문 복사 단추). 연결되지 않은 컴퓨터는 점선 고리(`draw::offline_ring`)에 이름과 지연이 muted다. 코어가 준 것이 없을 때(`DebugState::default()`)는 컴퓨터가 없고 사실이 모두 "—"다. 닫기와 복사는 그리기만 한다. 앱은 아직 이 창을 열지 않으므로 `pages::debug`는 디버그 빌드에만 있다(Library만 그린다). Library에 `debug`(시안 표본)와 `debug-empty`를 더했고, 시안 짝은 `debug`다(밝음·어둠에서 같다). `ui-compare.mjs`의 SHOTS에 `after`가 생겼다: 찍은 뒤 눌러 시안을 되돌린다(디버그 창을 열고 찍고 닫는다). 테스트는 10개다: View 6, 파형 3, 창 1.
- `8edb13f9` U6 Log 패널. 새 슬라이스 `pages::log`의 `LogView`가 시안의 상자를 그린다. 선은 ink, 오른쪽 위를 16px 깎았다. 머리 줄에는 줄 수(log 아이콘), 경고 수(1 이상이면 accent), 복사 단추(36px, 9px 깎임)가 있고, 그 아래 기록 줄이 온다. 줄은 26px 높이에 시각, 수준 아이콘(warn은 accent, info는 hair), 글이고, warn 줄은 왼쪽에 3px accent 막대가 붙는다. 넘치면 옆으로 민다. 코어가 아직 기록을 내보내지 않아 앱은 빈 상태(`LogState::default()`)다: 줄 0, 경고 0, 목록 없음. 복사 단추는 그리기만 한다. 새 아이콘은 `copy`·`info`다. Library에 `log`(시안 9줄)와 `log-empty`를 더했고, 시안 짝은 `log`다(밝음·어둠에서 같다). Library의 시안 페이지 너비는 `DRAFT_PAGE_WIDTH`로 이름을 바꿨다. 테스트는 6개다: View 5(시안 줄과 수, 빈 상태, 복사는 그리기만, warn 막대, info는 막대 없음), 창 1.
- `ec435bdb` U5 Settings 패널. 새 슬라이스 `pages::settings`의 `SettingsView`가 시안의 세 판(Network, Switching screens, Clipboard)을 두 열 그리드로 그린다. 판은 hair 선과 오른쪽 위 14px 깎임, 십자 셋, 22px 아이콘 제목이다. 그 안에 포트 고르기(Auto·Manual 라디오), 범위 상자(새 토큰 `faint`)와 수동 포트 칸, 숫자 칸 둘(ms), 스위치 넷이 있다. 컨트롤은 모두 그리기만 한다. 코어에 설정이 없어 앱은 빈 상태(`SettingsState::default()`)이고 Screen이 없다: 라디오는 고르지 않았고, 범위는 "—", 칸은 비었고, 스위치는 꺼졌다. 클립보드를 나누지 않으니 크기 알림 줄은 흐리다. shared에 시안의 `Toggle`과 `Option`(`OptionRow`)이 생겼고, 글꼴 Inter Tight 500(`SANS`)과 아이콘 `clipboard`·`keycap`·`warn`이 들어왔다. 패널 여백 24는 시안의 tabpanel처럼 `WindowView`가 갖는다(desk에서 뺐다). plate로 선을 그리는 상자의 십자가 1px 바깥에 있던 것을 `draw::marks_inside_plate`로 고쳤다(상세 패널도). `NO_VALUE`("—")는 `shared::text`로 옮겼다. Library에 `settings`(시안 값), `settings-manual`(수동 포트, 클립보드 안 나눔), `settings-empty`, `switches`를 더했고, 시안 짝은 `settings`와 `settings-changed`다(밝음·어둠에서 같다). `ui-compare.mjs`는 탭을 누른 뒤 포인터를 치운다. 시안이 탭 툴팁을 띄워 그림에 찍혔기 때문이다. 테스트는 9개다: View 5(시안 값, 빈 상태, 수동 포트, 이름, 그리기만), Toggle 2, 십자 1, 창 1.
- `f45859f4` U4e 선반 단추의 툴팁과 카드 이름표. 무시·되돌리기 단추에 포인터나 키보드 포커스가 오면 위에 "Ignore"·"Restore"(`TipAt::Top`: 시안처럼 단추의 패딩 상자 위 6px, 테두리 상자에서는 5px, 가운데). 그리기만 하는 놓기·놓기 되돌리기는 툴팁이 없다. 선반 카드가 `Role::Group`이 되어 이름표("pi-zero, macOS, waiting")가 접근성 트리에 나온다. Library `shelf-hover`(air-13의 무시 단추에 포인터)와 시안 `tray-hover` 짝: 툴팁의 자리·크기·색과 ink가 된 아이콘이 같다(밝음·어둠). 테스트 5개(위 툴팁 자리, 포인터·키보드로 툴팁, 그리기만 한 단추는 없음, 카드 이름표)와 무시 테스트에 이름표 단언.
- `f15b1de9` U4d 무시와 되돌리기를 코어 규칙으로. domain 선반의 컴퓨터마다 무엇이 되었는지(`Standing`: 새것·무시함, `OnShelf`), 새것만 무시하고 무시함만 되돌린다(`Shelf::ignore`·`restore`, 줄은 제자리). 선반은 앱이 도는 동안 무시한 것을 기억해서, 떠났다 돌아온 컴퓨터는 무시한 채로 오고 알리지 않는다(`Heard::AddedIgnored`, `PLAN.md`에 적음). `Msg::Ignore`·`Restore`, `Snapshot.shelf`가 `Vec<OnShelf>`. 선반 카드의 무시 ×·되돌리기 ↶가 동작한다: `ShelfActions`로 `Msg`를 보내고, Tab 자리이며(키 상태 포커스 핸들), Enter·Space로 눌리고, 키보드 포커스에 링, 포인터가 오면 아이콘이 `ink`. 선반 자체는 시안의 `tabindex="-1"`처럼 Tab 자리에서 빠졌고(Tab: 열린 탭 → 선반의 단추 → 알림), 알림을 누르면 여전히 선반에 포커스가 간다. Desk 탭의 점과 "N waiting"은 새것만 센다(`ShelfState::waiting`). testkit에 `waiting`·`ignored`. 테스트 11개(domain 4, app 2, api 1, View 1, 창 4: 시안 spec 242–249줄)와 Tab 순서가 바뀐 기존 테스트 다섯.
- `02c6b026` U4c 선반을 배치판의 다섯 칸으로. 칸은 선반 너비의 5분의 1(판의 칸과 같은 182.4)에 4:3 상자와 그 아래 12px, 칸 사이 점선, 빈 칸도 다섯까지. 카드는 판의 카드와 같은 margin으로 서고, 깎인 모서리·아이콘 줄·이름을 판 카드와 나눠 쓴다(`ui::card_face`). 모양 셋(`ShelfCardLook`): 새것은 accent 테두리와 `panel`, 고리 new / 무시함은 점선 `hair` 테두리와 흐린 글, 고리 empty / 놓음은 점선과 `muted`, 고리 live. 카드 아래 5px에 28px 단추(새것: 무시 ×·놓기 ↑, 무시함: 되돌리기 ↶, 놓음: 놓기 되돌리기 ↶), 모두 그리기만. 선반은 화면 읽기 프로그램에 영역 "Found nearby"와 "N waiting"(새것만 센다)으로 나온다. 높이 150.5(시안 150.78). `draw`에 점선 판 테두리(`Border`, `edged_plate`, 시안 그림에서 잰 3.4·1.6), 고리 `empty_ring`·`live_ring`. 고리 선 굵기는 시안의 24칸 격자의 한 칸이 되었다(`new_ring`도, 전에는 1px). 앱의 선반 카드는 모두 새것이다(무시는 U4d, 놓기는 3단계). 새 아이콘 `close`·`undo`. Library `shelf-three`가 시안 표본(air-13, surface-7, kiosk-02 무시함)이 되었고 `shelf-placed`(air-13을 놓은 뒤)가 생겼다. `ui-compare.mjs`의 `press`가 목록을 받아 시안의 `tray-placed`를 찍는다. 테스트 4개(칸 자리와 높이, 단추 자리와 이름, "N waiting", 단추가 비활성).
- `f391ef87` U4b 배치판의 연결선과 지연. 이웃한 두 컴퓨터 사이에 선(오른쪽·아래, `Toward`), 가운데 고리, 살아 있으면 accent 실선과 점, 아니면 `hair` 점선과 점선 고리, 재어 둔 값이 있으면 지연 "N ms"(가로는 고리 위 가운데, 세로는 오른쪽). 선의 두 끝은 순수 함수 `join_ends`(시안 `box`)이고, 지연 글은 판 크기의 비율에 px를 더한 자리에 둔다(`join_middle`). 시안의 "link"는 연결("connected")과 헷갈려 "join"으로 불렀다(`JoinState`, `JoinLook`). 코어에 연결이 없어 앱의 목록은 비어 있고, 표본은 Library `board`(시안 둘)와 `board-down`(세로, 시안 짝 없음)에만. 테스트 5개(두 끝 계산 둘, 지연 글 자리 둘, api 하나).
- `a7aa62f7` U4a 배치판과 상세 패널. Desk 패널이 시안 `LayoutView`의 틀이 되었다: 왼쪽 열에 배치판(5×3 칸, 점선과 십자, 모니터 모양 카드), 그 아래 16px에 지금의 선반, 28px 힌트 줄 자리, 오른쪽 260px 열에 상세 패널. domain에 `Desk`·`Cell`·`Placed`가 생겼다: 새 desk는 이 컴퓨터만 가운데 칸(C2, `Cell::MIDDLE`)에 둔다. `Snapshot.desk`가 그것을 싣고, 앱 배치판은 이 컴퓨터 카드(주황, 고름 표시) 하나를 그린다. 카드 셋의 모양(이 컴퓨터 주황, 연결 흰 판, 끊김 빗금 `draw::hatch`), 조종 중 커서, 받침대, 고름 표시(`brackets`). 상세 패널은 고른 컴퓨터의 이름, OS 아이콘과 주소(코어가 모르면 —), 자물쇠와 암호화(없으면 흐린 —), 빼기 단추(이 컴퓨터는 0.45로 흐림). 카드와 빼기 단추는 그리기만. OS 아이콘·이름은 `pages::desk::lib`로 모였다. 새 아이콘 `trash`, 표시 `Corner::TopRight`·`BottomLeft`. Library `board`·`inspector`·`inspector-this-computer`(시안 표본), `ui-compare.mjs`에 `press`(누른 뒤 찍기). 테스트 15개(domain 2, app 1, api 3, 창 5, View 3, 빗금 자르기 1).
- `2738f206` U3c 알림을 패널 칸으로. 창 안 알림이 `DeskScreen`에서 나와 `NoticeScreen`(`pages::desk`, `ShowShelf`를 내보낸다)이 되었고, `Root`가 그것을 `WindowView::notice`로 패널 칸 오른쪽 위(top 16, right 24)에 띄워 어느 페이지에서나 보인다. 알림을 누르면 `Root::show_shelf`가 Desk 페이지를 열고 선반에 포커스를 준다. OS 배너도 같다(`notifier::deliver`·`answer_presses`가 이제 `Root`를 잡는다). 다른 페이지가 열려 있고 선반에 컴퓨터가 있으면 Desk 탭 오른쪽 위에 8×8 accent 점(`TabsView::shelf_waiting`, 시안의 `badge`). 무시한 컴퓨터가 생기는 U4 전까지는 선반의 모든 컴퓨터가 새것이다(`DeskScreen::shelf_waiting`). 화면 읽기 프로그램에는 점을 알리지 않는다(시안과 같다). Library `tabs-settings`에 점. 테스트 4개(모든 페이지에서 알림 자리, 알림을 누르면 Desk와 선반 포커스, 다른 페이지에서 배너, 탭 점: 시안 spec 394–456줄).
- `bf8865c1` U3b 탭 키보드와 툴팁. 열린 탭만 Tab 순서에 들고(탭 → 선반 → 알림), 탭 목록에서 화살표(끝에서 돌아감)·Home·End로 페이지를 열며 포커스가 따라간다(`page_for_key`). 탭을 누르면 시안의 단추처럼 그 탭이 포커스를 받는다(고리 없이). 창 어디서나 Cmd·Ctrl-1·2·3이 페이지를 연다(`keymap`의 전역 action이 활성 창을 `Root`로 읽어 `Root::open`). 키보드 포커스가 온 탭에 고리, 포인터나 키보드 포커스가 있는 탭 오른쪽 8px에 이름 툴팁(`TipAt::Right`). 탭 포커스 핸들과 hover는 View의 keyed state. Library 이야기에 `pointer`(그림을 찍을 때 포인터가 머무는 자리)를 더해 `tabs-hover`로 포인터를 올린 탭을 시안과 나란히 본다. 테스트 9개(Tab 순서 둘, 화살표, Cmd·Ctrl 숫자, 누르면 포커스, 툴팁 둘, 키 함수, 오른쪽 툴팁 자리). 처음 Tab이 이제 Desk 탭으로 가서 선반·알림 포커스 테스트 넷은 Tab을 한 번 더 누른다.
- `92ae652e` U3a 탭 줄. 창 왼쪽에 시안의 탭 셋(Desk·Settings·Log)을 그린다(`app::window::TabsView`): 48px 탭, 고른 탭의 `panel2` 바탕과 왼쪽 accent 막대, 안 고른 탭은 흐린 아이콘에 포인터가 오면 `ink`. 탭을 누르면 `app` 층의 지금 페이지(`Page`, `Root`가 가진다)가 바뀌고, 툴바 제목(아이콘과 이름)과 패널 칸이 따른다. `PageTitle`은 `Page`로 바뀌었다. Settings·Log 패널은 아직 비었다. 화면 읽기 프로그램에는 탭 목록 "Sections"(세로), 탭마다 이름·선택·위치, 열린 페이지의 탭 패널이 나온다. 시안은 패널 셋을 한 칸에 겹치고 나머지를 숨기지만 창 크기가 고정이라 열린 것 하나만 그린다. 시안의 제목 `Swap`(이름 셋이 가장 넓은 자리를 차지)은 제목 뒤에 따라오는 것이 없어 옮기지 않았다. 새 아이콘 `settings`·`log`. Library에 `tabs-desk`·`tabs-settings`, `ui-compare.mjs`에 탭 칸 둘. 테스트 4개(자리, 처음 열린 페이지의 접근성 트리, 누르면 열림, 바꿔도 창이 움직이지 않음: 시안 spec 148줄).
- `92219fe2` U2b 툴팁. 시안 `Tip.svelte`를 `shared::ui::tip`에 옮겼다: `Tip`은 집(호스트) 6px 아래 가운데에 떠서(`deferred`) 아무것도 밀지 않고, 150ms 기다린 뒤 Tailwind 기본 곡선(`shared::motion::standard`, cubic-bezier(0.4, 0, 0.2, 1))으로 150ms 스며든다. 사라질 때는 바로, 움직임 줄이기면 바로 보인다. 상자 `TipLabel`은 `plate` 바탕과 테두리, `onplate` 글, Mono 500 11px, 글자 사이 0.06em(`shared::text::spaced_line`). 툴바의 상태 칸 다섯이 포인터가 올라온 동안 이름을 띄운다(칸마다의 hover는 `use_keyed_state`의 보기 상태). 시작 단추에는 없다. 화면 읽기 프로그램에는 나오지 않는다(시안의 `aria-hidden`). Library에 `tip`, `ui-compare.mjs`는 시안의 칸에 포인터를 올려(`hover`) 툴팁을 찍는다. 테스트 5개(곡선, 기다림과 스며듦, 집보다 좁거나 넓을 때의 자리, 칸에 올리면 뜨고 나가면 사라짐, 시작 단추에는 없음).
- `d543a116` U2a 툴바. 툴바 줄에 시안의 툴바를 그린다(`app::window::ToolbarView`): 지금 페이지의 아이콘과 이름("Desk", Chakra Petch 26px), 상태 다섯 칸(Connected, In control, Latency, Port, Key exchange: 칸마다 고정 너비라 값이 바뀌어도 단추가 움직이지 않는다), 시작 단추. 코어에 공유가 없어 앱은 시안의 멈춘 상태다: 값은 모두 `—`, 흐린 글, 꺼짐 O 단추. 시작 단추는 그리기만 하고 접근성에는 비활성으로 나온다: GPUI div에 disabled가 없어 `shared::a11y::Disabled`가 accesskit 노드에 직접 적는다(새 의존 accesskit 0.24, 테스트에 serde_json). 화면 읽기 프로그램에는 상태 줄 "Stopped"(`Role::Status`)와 heading "Desk"가 나온다. 새 토큰 `muted`, 아이콘 여덟, 글꼴 JetBrains Mono 400. Library에 `toolbar-sharing`·`toolbar-stopped`, 창 이야기는 공유 중 표본. `ui-compare.mjs`는 시안의 단추를 꾹 눌러(`hold`) 멈춘 툴바도 찍는다. 테스트 5개(자리, 접근성 트리, 상태가 바뀌어도 움직이지 않음, 비활성 둘).
- `ec687925` GPUI를 crates.io 0.3.0으로. 2026-12-09에 GPUI가 독립 저장소 zed-industries/gpui로 나와 crates.io에 0.3.0이 올라왔다. zed git 핀 대신 `=0.3.0`으로 묶었다. 코드는 그대로이고 `gpui_apple`이 `gpui_platform_apple`로 이름만 바뀌었다. lock에 git 출처가 없어져 `deny.toml`의 `allow-git`을 지웠다(font-kit·xim·scap 포크는 `zed-font-kit`·`zed-xim`·`zed-scap`으로 crates.io에 있다). 툴체인 1.100.0은 그 판과 같다. 이 Mac에서 check.sh, ignore 테스트, 릴리스 빌드, 나란히 보기(창 그림이 전과 같음)를 확인했다. gpui-kit은 아직 `gpui-pre`에 묶여 있어 그대로 들이지 않는다.
- `54343a30` U1a `micro` 글자 간격. `shared::text`의 `SpacedLine`이 한 줄 글을 `layout_line`으로 모양 짓고 글리프마다 0.14em씩 밀어 `paint_glyph`로 그린다(CSS `letter-spacing`처럼 마지막 글자 뒤에도 간격이 붙어 상자 너비에 든다). 글꼴·크기·색·`.truncate()`는 둘레의 글 스타일에서 읽고, 자리가 좁으면 줄어들어 말줄임을 그린다. `micro`의 줄 높이도 시안처럼 1.2em(13.8px)이 되었다. 제목 줄 "BURROW"와 알림 둘째 줄의 글자 사이와 너비가 시안과 같다(밝음·어둠). 접근성은 전과 같다: id 없는 글이라 트리에 나오지 않고, 알림 카드는 자기 `aria_label`이 있다. macOS 테스트 2개(CoreText로 잰 너비·높이, 좁은 상자에서 넘치지 않음).
- `e0f03718` U1 창 뼈대. 데스크 창이 시안 창의 크기(1312×841)와 줄이 되었다: 제목 줄, 툴바 줄(81), 왼쪽 64px 탭 줄과 패널 칸, 발밑 줄(36). 틀은 `app::window`의 `WindowView`가 그리고 `Root`는 그것에 Desk 화면을 넣기만 한다. 툴바·탭·발밑 줄은 비어 있다. 줄의 자리와 패널 오른쪽 위의 알림은 시안에서 잰 값으로 테스트한다(시안 테스트 "a computer found nearby is announced inside the window, at the top right of the panel"을 옮김). Library에 창 이야기(`window`)가 생겼고 시안 창과 나란히 본다.
- `ed368e07` U0 시안 비교 도구. `node scripts/ui-compare.mjs`가 Library 이야기를 헤드리스로 그리고(macOS ignore 테스트 `story_pictures`), 시안 부분을 Playwright로 찍어, 짝마다 나란히 붙인다(쓰는 법은 "다음" 위). Library 이야기는 표 하나(`STORIES`: 키, 제목, 시안 안에서의 너비, View)가 되어 창과 그림이 같은 것을 그린다. 새 dev 의존은 macOS의 `gpui_apple`(같은 GPUI 핀)과 `gpui_platform`의 `test-support`.
- `38d2a466` 앱을 시안대로 가져가기로 한 결정과 그 규칙. `AGENTS.md`(UI 규칙 한 줄, "Build ahead"의 예외), `design/UI.md` "Porting the draft"(옮길 범위, 값의 출처, 지어낸 데이터 없음, 그리기만 한 컨트롤, 나란히 보기, `pages::log`), `ARCHITECTURE.md` §1의 이유, 이 파일의 U 단계와 "그리기만 한 컨트롤". 코드는 바꾸지 않았다.
- `b9f8f6e0` 실제 컴퓨터 두 대(이 Mac과 같은 LAN의 Windows 11 PC)에서 1단계를 확인했고, 디버그 번들을 따로 떼고 앱 아이콘을 넣었다.
  - 두 대: 서로의 선반에 OS 아이콘과 이름으로 보인다. 창이 활성이면 창 안 알림, 아니면 OS 알림(macOS 배너 "Found nearby, waiting on the shelf.", Windows 토스트)이 양쪽에서 떴다. Windows 창을 닫으면(WM_CLOSE) 0.5초 안에 끝나며 mDNS에서 내리고, Mac 선반에서 몇 초 안에 빠졌다. Windows 빌드는 그 PC에서 `cargo build -p burrow --locked`로 했다.
  - 디버그 번들: `scripts/bundle-macos.sh`가 디버그면 `io.github.bunny-holes.burrow.dev`·"Burrow Dev", `--release`면 `io.github.bunny-holes.burrow`·"Burrow"를 `Info.plist`의 `@APP_ID@`·`@APP_NAME@`에 넣는다. bin의 `set_app_identity`(Windows AUMID, Linux 앱 id)도 `cfg!(debug_assertions)`로 같게 한다. 새 ID라서 로컬 네트워크·알림 권한 창이 다시 떴고, 둘 다 허용했다.
  - 서명: 키체인의 Apple Development 신원을 `BURROW_SIGN_IDENTITY`로 주어 서명했다(`codesign --verify --strict` 통과). 신원 이름과 해시는 저장소에 적지 않는다.
  - 아이콘: `crates/burrow/macos/icon.svg`(시안 `Logo.svelte`를 밝은 색으로, Apple의 1024 캔버스에 824 격자)를 번들 스크립트가 `sips`로 열 가지 크기로 그려 `iconutil`로 `Contents/Resources/Burrow.icns`를 만든다. 설치할 도구는 없다. Windows 실행 파일의 아이콘은 아직이다(리소스를 넣을 크레이트가 필요하다).
- `b59a799b` 이 Mac에서 번들 앱을 켜고 사람이 보는 가운데 눈으로 확인했고(예전 다음 1번), 거기서 찾은 버그 둘을 고쳤다.
  - 키보드: style mask를 바꾸면 AppKit이 창 자신을 first responder로 둔다. 그러면 키 누름은 key equivalent로만 GPUI에 닿고 뗌은 닿지 않아, 포커스된 알림에서 Enter·Space가 아무것도 하지 않았다. `chrome::frameless`가 style mask를 바꾼 뒤 GPUI 뷰를 `makeFirstResponder:`로 되돌린다. gpui 테스트는 AppKit을 거치지 않아 이것을 못 본다. 번들에서 손으로 확인했다.
  - 글꼴: 예전 Chakra Petch 600 파일에는 typographic family(nameID 16)가 없어 OS가 family를 "Chakra Petch SemiBold"로 읽었고, GPUI는 말없이 다른 글꼴로 카드 이름을 그렸다. google/fonts의 `ChakraPetch-SemiBold.ttf`(v1.000)로 바꿨다. 글꼴 테스트는 이제 OS가 읽는 family(16, 없으면 1)와 굵기를 skrifa로 읽어 `DISPLAY`·`MONO`와 맞춘다(옛 파일에서 실패하는 것을 봤다). 새 개발 의존 skrifa 0.44(MIT OR Apache-2.0, GPUI가 usvg로 이미 들여온다).
  - 확인한 것: 깎인 창·그림자·단추 셋, Minimize·Zoom, 제목 줄 끌기, 알림 권한 창의 이름과 문구, 실제 배너(제목은 컴퓨터 이름, 본문은 한 줄), 배너를 누르면 최소화된 창이 앞으로 온다, 창 안 알림(4초, 포커스가 있는 동안 머묾), Tab·Shift-Tab과 포커스 링, Enter, Cmd-Q(한글 입력 상태에서도), 앱 메뉴의 Quit, Close, Dock의 Quit(약 0.5초에 끝나고 같은 Mac의 다른 인스턴스 선반에서 1–6초 안에 빠짐), 로고 20px, Library. 테스트 1개를 바꿨다.
- `035b722e` macOS 앱 번들. `scripts/bundle-macos.sh [--release]`가 `burrow`를 빌드해 `target/<profile>/Burrow.app`으로 묶는다: 틀 `crates/burrow/macos/Info.plist`(번들 ID, 숫자 버전 `2.0.0`, macOS 12 이상, 로컬 네트워크 문구와 `_burrow._udp`), `PkgInfo`. 서명은 `BURROW_SIGN_IDENTITY`의 키체인 신원으로, 없으면 ad-hoc으로 하고 그렇다고 알린다. stdout에는 번들 경로 한 줄. shellcheck, ad-hoc 서명 확인(`codesign --verify --strict`), 잘못된 인자는 종료 코드 2. 앱은 켜지 않았다(권한 창이 사람의 화면에 뜬다).
- `6f413e40` bin 2a. `burrow`를 켜면 desk 창이 진짜 코어와 함께 뜬다. `gpui_platform::application()`(font-kit·wayland·x11)에 `burrow_ui::Assets`, `set_app_identity`, `open_desk`, 코어는 `core` 스레드에서 `MdnsDiscovery`·UI 어댑터·`SystemClock`으로 돈다. 코어가 끝나면(Close·Cmd-Q의 `Msg::Quit`) bin이 join하고 `cx.quit()`, GPUI가 먼저 끝나면(Dock의 Quit, 로그아웃) `on_app_quit`이 `Msg::Quit`을 보내고 GPUI가 허락하는 200ms까지 기다린다. 이 컴퓨터는 켤 때마다 새 id(OS 난수 hex 32자), 호스트 이름 그대로, 빌드의 OS. 로그는 stderr(`BURROW_LOG`, 기본 `info`), 패닉 훅이 패닉을 남긴다. 디버그 빌드의 `--library`는 Library만 연다. Linux CI에 GPUI가 링크하는 라이브러리 넷, `deny.toml`에 zed-industries 포크 둘(font-kit, xim-rs). 이 Mac에서 띄워 깎인 창이 뜨고 mDNS가 이 컴퓨터를 알리고 듣는 것을 봤다. 끝내기 길은 아직 손으로 밟지 않았다(2번). 테스트 5개.
- `4859b971` `burrow-ui` 1l. 키보드: `app::keymap`이 Tab·Shift-Tab을 `window.focus_next/prev`에 묶는다(선반, 그다음 알림). 키보드로 닿은 곳에는 시안의 `:focus-visible`처럼 3px 밖에 1.5px accent 링을 그린다(`shared::draw::focus_ring`, 깎인 모서리와 평행하게, `focus_visible`이 포인터로 닿은 곳은 거른다). 선반의 링은 스크롤 상자 바깥에 있다. 알림은 포인터나 키보드 포커스가 있는 동안 머물고(`NoticeHolds`), 포커스된 알림은 Enter·Space로 눌린다. `Quit` 동작은 `Msg::Quit`을 보낸다: macOS의 Cmd-Q, 앱 메뉴 "Quit Burrow". gpui 테스트 6개(macOS만 하나), 단위 테스트 1개.
- `3f162bb1` `burrow-ui` 1k. 제목 줄의 로고: 시안의 `Logo.svelte`(32단위)를 `shared::logo`가 경로로 그린다(깎인 판, 굴, 기운 귀 둘과 그 안쪽, 귀 아래를 덮는 굴의 앞쪽 반). 색은 테마를 따르고, 로고만의 세 색(`logo_hole`·`logo_ear`·`logo_ear_inside`)은 밝음·어둠이 같다. 제목 줄의 "BURROW" 앞에 20px, Library에 `logo` 이야기. 테스트 3개.
- `625eea17` `burrow-ui` 1j. 창 안 알림의 움직임과 그림자: 오른쪽 12px에서 180ms 동안 스며들며 오고(`NoticeMotion::Arriving`), 닫힐 때 같은 길로 사라진다(`Leaving`, 그동안은 누를 수 없고 `NOTICE_FADE` 뒤에 지운다). 이징은 시안의 CSS `ease`를 `shared::motion::ease`(cubic-bezier를 이분법으로 풂)로. `reduce_motion`이면 바로 지운다. 그림자는 `theme.shadow`(검정 25%)의 상자 그림자라 깎인 모서리는 따르지 않는다. gpui 테스트 4개, 단위 테스트 2개.
- `bc1b767a` `burrow-ui` 1i. 알림을 누르면 선반으로: 창 안 알림을 누르면 알림이 닫히고 키보드 포커스가 선반(`DeskScreen.shelf_focus`, `ShelfView::focus`)으로 간다. OS 배너를 누르면 `notifier::answer_presses`가 tag에서 종류를 다시 읽어(`kind_of`, `kind_tag`의 짝) 앱과 desk 창을 앞으로 가져오고 선반에 포커스를 준다. 읽을 수 없는 tag와 닫힌 창에는 아무것도 하지 않는다. gpui 테스트 4개, 단위 테스트 2개.
- `40c68881` `burrow-ui` 1h. desk 창의 틀: 1420×800 가운데, 시스템 제목 줄 없이 투명 배경(X11·Wayland는 클라이언트 꾸밈). macOS는 `app::window::chrome`이 objc2로 style mask에서 제목 비트를 뺀다(`unsafe` 한 곳, 크레이트는 `deny(unsafe_code)`). 뿌리 뷰 `app::root::Root`가 오른쪽 위·왼쪽 아래 30px를 깎은 판, 십자 표시 둘, `TitleBarView`(Close·Minimize·Zoom, 나머지는 끌기 손잡이와 "BURROW")를 그리고 그 아래에 DeskScreen을 둔다. Close는 `Msg::Quit`을 보낸다(트레이가 생기기 전까지 닫기는 끝내기). `shared`로 내린 것: `callback::Callback`, `text::micro`(둘째 쓰임). 토큰 `panel2`. 새 의존 objc2 0.6.5(MIT, macOS만). gpui 테스트 4개(창 크기, 단추 차례, Close로 코어 끝남, 선반 자리)와 `outline` 테스트.
- `d5eff451` `burrow-ui` 1g. `Notifier` 어댑터: 코어가 OS에 맡긴 알림을 `Presenter`와 같은 채널(`ToUi`)로 GPUI 전경 작업에 넘겨 `show_system_notification`으로 올린다. 제목은 컴퓨터 이름, 본문은 한 줄, `tag`는 종류와 컴퓨터 id(같은 소식은 앞 배너를 바꾼다). 작업은 깰 때마다 쌓인 것을 다 꺼내 알림은 모두 올리고 스냅숏은 가장 최근 것만 보이며, 창이 닫혀도 채널이 닫힐 때까지(코어가 끝날 때까지) 산다. `open_desk`는 `UiAdapters { presenter, notifier }`를 돌려준다. gpui 테스트 4개(배너 모양, 닫힌 창 뒤의 배너, 스냅숏을 건너뛰어도 알림은 모두, 진짜 코어 스레드에 진짜 어댑터).
- `9b7a678a` `burrow-ui` 1f. 창 안 알림: `Snapshot.notice`를 desk 창 오른쪽 위(top 16, right 24)에 340×64 `NoticeCardView`로 띄운다. 4초 뒤 스스로 닫히고, 포인터가 있는 동안 머물고, 누르면 닫힌다. 번호가 같은 스냅숏은 다시 띄우지 않는다(DeskScreen의 보기 상태). 토큰 `plate`·`onplate`·`onaccent`·`hover`, 글꼴 JetBrains Mono 500(OFL-1.1), 아이콘 arrow-up. Library에 `notice-found`. gpui 테스트 6개는 `advance_clock`으로 시간을 넘긴다.
- `fd5d6db3` `burrow-ui` 1e. desk 창이 활성인지를 `Msg::WindowFocus`로 코어에 보낸다: 열 때 한 번, 바뀔 때마다(`observe_window_activation`), 창이 닫혀 DeskScreen이 놓일 때 `Inactive`. `open_desk(cx, to_core: Outbox)`. 테스트 2개는 진짜 `burrow_app::run`을 가짜 포트로 스레드에서 돌려, 활성일 때는 창 안·비활성이거나 닫혔을 때는 OS로 가는지 본다.
- `3fdafca3` `burrow-ui` 1d. `app::library`(디버그 빌드에만): 선반을 빈 것, 시스템마다 한 대씩 세 대, 칸을 넘는 일곱 대로 한 창에 그린다. 공개 입구는 `burrow_ui::open_library`(bin이 `--library`일 때 부른다). Library가 쓰는 선반 타입은 `pages::desk`가 `cfg(debug_assertions)`로만 다시 내보낸다. 테스트 3개(이야기마다, 표본 카드마다 그려지는지).
- `12ab2de8` `burrow-ui` 1c. `shared::assets`가 글꼴과 아이콘을 바이너리에 넣는다: `Icon`(지금은 Mac·Windows), `Assets`(`AssetSource`, `burrow_ui::Assets`로 공개), `load_fonts`(`open_desk`가 부름). 글꼴은 카드 이름이 쓰는 Chakra Petch 600 하나, `REUSE.toml`에 OFL-1.1로. 선반 카드가 왼쪽 위에 OS 아이콘을 그린다. 테스트 4개(아이콘 읽기·목록, 글꼴 이름표가 `DISPLAY`와 같은지).
- `683b12c4` CI에서 macOS 작업을 뺐다. GitHub가 `bb4fbac6`에 macOS arm64 러너를 세 번 배정하지 못했다. macOS는 푸시 전에 이 Mac에서 `scripts/check.sh`와 ignore 테스트를 돌린다(`AGENTS.md` Checks). `bb4fbac6`도 그렇게 확인했다.
- `bb4fbac6` `burrow-ui` 1b. 아키텍처 테스트가 `burrow-ui/src`의 파일도 읽는다(`ui_rules.rs`). 경로로 레이어·슬라이스·슬라이스 파일·View·theme을 가리고, 글자를 줄마다 훑어 UI 규칙 다섯을 본다. 규칙마다 그것만 깨는 픽스처, 뷰가 없으면 `CORE_IN_VIEW`가 실패하는 `READ_NO_VIEW`. 매니페스트 픽스처 넷에는 깨끗한 `burrow-ui`를 더했다. 새 의존 없음.
- `021f851b` `burrow-ui` 1a. GPUI 핀(`default-features = false`, 플랫폼 없이)과 deny의 zed git 허용. `pages::desk`가 스냅숏의 선반을 그린다: `api::shelf_state`(순수), `ShelfView`(다섯 칸, 넘치면 가로 스크롤), `ShelfCardView`(새로 찾은 카드 모양), `DeskScreen`. `app::notifier`의 `UiPresenter`는 async-channel로 넘기고 GPUI 전경 작업 하나가 가장 최근 스냅숏만 보인다. `app::theme`이 창의 밝기를 따라 `Theme` 전역을 바꾼다. 공개 입구는 `burrow_ui::open_desk`. 테스트 6개(gpui 테스트 셋 포함).
- `7c54b9a2` 1단계의 `burrow-discovery`. mdns-sd 0.22.1로 `MdnsDiscovery`(켤 때 데몬을 만들고, 끌 때 내려서 goodbye를 보냄). 기록 번역은 순수 함수(`record.rs`): TXT `id`·`v`·`os`·`name`, 인스턴스 이름은 `id`의 앞 63바이트, 이름은 250바이트로 자름, 주소는 정렬·중복 제거. testkit의 가짜를 여러 컴퓨터가 나누는 `NearbyNetwork`로 바꾸고, `Discovery` 계약 묶음 넷을 가짜와 진짜(ignore, 이 Mac에서 통과) 모두에 돌린다.
- `79ced8b2` 1단계의 domain·app. domain은 `ComputerId`(속을 모르는 newtype), `ComputerName`(주장을 정리: 제어 문자 지우기, 63자), 선반(64대, 이 컴퓨터는 안 올림), 알림 규칙(창이 활성이면 창 안, 아니면 OS 알림. 시작하고 5초는 조용히). app은 `State`·`Msg`·`Effect`·`Snapshot`·`update`, 포트 넷(`Discovery`, `Presenter`, `Notifier`, `Clock`), `run`(포트가 바로 돌려준 답은 우편함의 다음 메시지보다 먼저 처리). testkit에 포트마다 가짜와 빌더. 테스트 27개.
- `d11cd841` 1단계의 워크스페이스와 아키텍처 테스트. 워크스페이스(크레이트 여섯은 아직 빈 껍데기), 린트, domain·app의 `clippy.toml`(시계·파일·네트워크·환경·잠자기 금지, 실제로 막히는 것 확인), `deny.toml`, `scripts/check.sh`, 3 OS CI와 `reuse` 작업. 아키텍처 테스트: 매니페스트 규칙 셋, 규칙마다 깨는 픽스처, 아무것도 읽지 않은 규칙은 실패.
- `919970e0` 넷째 알림(클립보드가 너무 큼)과 그 스위치.
- `448a5613` 적대적 검토를 반영했다. UI 규칙을 `design/UI.md`로 옮기고, 위의 덜어 낸 것·넣은 것을 적용하고, GPUI·도구에 대한 틀린 사실을 고쳤다(`ARCHITECTURE.md` §2–§5, `PLAN.md` §0–§5).
- `b93ced89` `burrow-ui`의 역할, 배치 사다리, 상태 거주지, 이 파일.
- `ec5b2c93` `AGENTS.md`를 네 원칙으로 정리했다.
- `983cd226` Deskflow 코드, CMake·Qt 빌드, 옛 CI와 라이선스를 지웠다. LICENSE·REUSE.toml을 GPL-3.0-or-later로 새로 썼다.
- `a5fc8c7b` `7d9d66fc` `65e48b5e` `62075026` 설계, 계획, 브랜치·미리보기 태그 규칙.
- 화면 시안: Svelte 테스트 76개 통과(`design/`). GPUI 시제품(zed `9c4be02`)은 macOS에서 빌드·확인했다.

## 진행 중

- 없음.

## 다음: 2단계 연결, 3단계 마우스·키보드, 4단계 클립보드

규칙은 `design/UI.md` "Porting the draft". 시안은 `design/src/lib/components/AppWindow.svelte`와 그것이 담는 것, 값은 Tailwind 클래스와 `design/src/lib/theme/burrow.css`에서 읽는다. 한 번호가 커밋 하나보다 크면 루프가 하위 단계(U4a, U4b…)로 나눠 여기에 적는다. 모든 단계는 커밋 전에 시안과 나란히 본다(밝음·어둠).

나란히 보기: 저장소 뿌리에서 `node scripts/ui-compare.mjs`. Library 이야기를 하나씩 헤드리스로 그리고(macOS ignore 테스트 `story_pictures`, Metal·CoreText, 배율 2, `target/ui-compare/app/`), `design/`에서 `vp dev`(포트 5199)를 띄워 Playwright로 시안 부분을 `data-anchor`로 밝음·어둠에서 찍고(`draft/`), 스크립트의 `PAIRS`에 적힌 짝을 나란히 붙인다(`side/`). 부분을 옮기는 단계는 이야기(`app::library`의 `STORIES`, 시안 창이 그 부분에 주는 너비), 찍을 곳(`SHOTS`), 짝(`PAIRS`)을 더한다. 시안에서 눌러야 나오는 상태(알림, 묻는 창)는 그 단계에서 `SHOTS`에 누르기를 더한다. 그림은 `target/` 밖으로 내지 않는다.

지금 앱과 시안의 차이(1600px 페이지, 단계마다 고친다):
- 창: 크기, 테두리, 깎인 모서리, 십자, 줄과 선의 자리는 시안과 같다. 발밑 줄의 디버그 단추도 자리, 크기, 색이 같고, 시안의 "DRAFT 04" 자리에 앱 버전이 나온다. 눌린 단추(accent)는 시안에서 디버그 창이 발밑 줄을 덮어 짝이 없고, `window-debug-open` 이야기로 본다. 창 이야기(`window`)의 패널은 비어 있다.
- 배치판: 판, 칸 선, 십자, 카드 셋의 모양(빗금 포함), 조종 중 커서, 받침대, 고름 표시가 시안과 같다(밝음·어둠). 연결선, 가운데 고리, 지연 "2 ms"도 같다. 세로 연결은 시안 표본에 없어 `board-down` 이야기로만 본다. 고르는 중(`board-picking`, `board-picking-taken`)의 받는 칸, 찬 칸의 빗금, 어두운 막과 X도 시안과 같다. 받는 칸의 점선은 앱이 조금 촘촘하다(`ARCHITECTURE.md` §4). 판 높이는 GPUI가 0.5px로 맞춰 411.5(시안 411.3). 시안 board 그림 왼쪽 위에 찍히는 검은 "sk" 조각은 시안 페이지의 다른 요소가 비친 것이라 앱과 상관없다.
- 상세 패널: 상자, 표시 셋, 이름, 주소 줄, 자물쇠 줄, 빼기 단추와 그 흐림이 시안과 같다(desk-pc와 이 컴퓨터, 밝음·어둠). 앱에서 주소는 코어가 아직 몰라 —다.
- 툴바: 자리, 크기, 아이콘, 색, 멈춤·공유 중 모양이 시안과 같다. 제목 "Desk"가 시안보다 1px쯤 위에 있어 보이는데, 시안 그림이 소수 자리에서 잘려 생긴 것인지 아직 가려내지 않았다.
- 탭: 자리, 크기, 막대, 바탕, 아이콘 색, 포인터를 올린 탭의 색이 시안과 같다. 탭 툴팁의 자리는 테스트로 시안과 같다(탭 오른쪽 8px, 세로 가운데). `tabs-hover` 앱 그림 오른쪽 끝 한 기기 픽셀에 툴팁 왼쪽 끝이 비치는데 시안 그림에는 없다. 툴팁이 탭 칸 오른쪽 끝에서 0.5px 앞에서 시작하는 것은 둘이 같아 잘라 찍는 차이로 보고 그대로 둔다. 시안의 Settings 화면에서 Desk 탭의 점(데모 데이터에 새 컴퓨터가 있다)도 자리, 크기, 색이 같다.
- 툴팁: 크기(Latency 69×21), 자리, 색이 시안과 같다. 시안 그림의 가장자리에 1px 선이 비치는 것은 시안 툴팁이 소수 자리(1140.30, 550.34)에 있어 캡처가 1px씩 넓어진 것이다.
- 글자: 간격과 너비는 시안과 같다. 앱 글자가 시안 그림보다 조금 굵고 어둠에서 더하다. GPUI가 macOS의 글꼴 다듬기처럼 밝은 글자의 획을 굵게 그리기 때문이다(`ARCHITECTURE.md` §4). 맥 앱의 보통 모습이라 그대로 둔다.
- 선반: 칸, 높이, 카드 자리, 모양 셋, 고리, 단추와 그 자리가 시안과 같다(`tray`, `tray-placed`, `tray-picking`, 밝음·어둠). 선반 테두리와 칸 사이 점선은 앱이 조금 촘촘하다(GPUI `border_dashed()`의 무늬, `ARCHITECTURE.md` §4). 새 고리의 바깥 원은 시안처럼 2초마다 커지며 사라지고(sweep), 줄인 움직임에서는 불투명하게 멈춘다. 그림은 둘 다 줄인 움직임으로 찍으니 멈춘 모습을 견준다.
- Settings: 판, 십자, 제목, 라디오, 범위 상자, 숫자 칸, 스위치와 흐린 줄의 자리·크기·색이 시안과 같다(`settings`, `settings-changed`, 밝음·어둠). 시안 그림이 1px쯤 아래로 보이는 것은 시안 그리드가 소수 자리(y 599.59)에 있어 캡처가 반올림한 것이다. 앱 화면의 빈 상태(`settings-empty`)는 시안에 없어 짝이 없다.
- Log: 상자, 머리 줄의 아이콘·수·복사 단추, 줄의 시각·아이콘·글·warn 막대가 시안과 같다(`log`, 밝음·어둠). 몇 줄이 기기 픽셀 한 칸(CSS 0.5px) 위아래로 다르다. 26px 줄의 반올림 차이로 보고 그대로 둔다.
- 디버그 창: 껍데기, 머리 줄, 고리 둘(점선 포함), 이름, 파형, 지연, 사실과 복사 단추의 자리·크기·색이 시안과 같다(`debug`, 밝음·어둠). 시안의 파형은 1초마다 한 칸씩 흐르므로(`AppWindow.svelte`의 `setInterval`) 시안 그림의 모양과 지연은 찍은 때에 따라 Library 표본과 다를 수 있다. 시안 그림의 깎인 모서리 밖은 페이지 바닥이고 앱 그림은 이야기 틀의 바탕이라 그 삼각형만 다르다.
- 토스트와 묻는 창: 판, 깎인 모서리, 아이콘 상자, 글, 단추의 자리·크기·색이 시안과 같다(`toast`, `ask`, 밝음·어둠). 묻는 창 제목 글줄이 0.5px 아래, 설명이 0.5px 위에 앉는다(Chrome과 CoreText의 글줄 배치). 시안 토스트 그림 위 끝의 1px 줄은 시안 토스트가 소수 자리에 있어 생긴 것이다.
- 알림 카드: 판, 깎인 모서리, 아이콘 상자와 새 고리, 이름, 줄, 화살표의 자리·크기·색이 시안과 같다(`notice`, `notice-connected`, `notice-disconnected`, 밝음·어둠, 시안의 "근처에서 발견", "연결됨", "연결 끊김"을 눌러 찍는다). 연결됨·끊김에서 화살표 자리가 비는 것도 같다. 시안 그림 위 끝의 1px 줄은 시안 알림이 소수 자리에 있어 생긴 것이다. 로고는 창 그림에서 시안과 같다.
- 꾹 누르기 커서: 고리, 선, 가운데 점의 크기·색이 시안과 같다(`hold-cursor`, 밝음·어둠). 시안 그림에는 비치는 바탕 아래로 시작 단추의 테두리와 꺼짐 아이콘이 보이고, 앱 이야기는 고리만 그린다. 차는 호(`hold-cursor-held`)는 시안에서 누르는 800ms 동안만 보여 짝이 없어 눈으로 봤다(12시에서 시계방향).

1. 2단계 연결(`PLAN.md` §0, §1, §3). 하위 단계마다 커밋 하나:
   - 2a 끝남(`80ec6651`): `burrow-net`의 TLS, 지문.
   - 2b 끝남(`e80ae016`, `fec1240b`): `Transport` 포트와 `QuicTransport`.
   - 2c 끝남(`a811f8fd`): 연결 하나 닫기(`Transport::close`), 건 쪽(`Direction`), 메모리 가짜 `FakeTransport`와 `Wire`.
   - 2d 끝남(`767c2f86`): 코어가 듣고, 연결을 알고, 같은 컴퓨터와는 하나만 남긴다. bin이 `QuicTransport`를 잇는다.
   - 2e1 끝남(`9bfc46da`, `fe7c2733`): mDNS가 지문 id와 실제로 듣는 포트를 알리고, 들은 컴퓨터의 포트가 `Nearby`에 있다. 알리기는 듣기 시작한 뒤에 한다.
   - 2e2 끝남(`4a4c3efe`): 코어가 선반에 새로 온 컴퓨터에 한 번에 한 주소씩 건다(`Effect::Connect`). 이미 연결이 섰거나 거는 중이면 걸지 않는다.
   - 2e3 끝남(`b2337952`): 실제 어댑터로 코어 둘이 한 프로세스에서 서로 찾아 연결 하나를 남긴다(ignore 테스트). 끌 때 transport를 버리며 닫기가 나가기를 1초 안에서 기다린다. 남은 것: `stop` 바로 뒤 같은 범위로 `start`하면 아직 닫는 중인 포트를 건너뛸 수 있다(다시 시작하는 일이 생길 때 본다).
   - 2e4 끝남(`31b794ec`): 선반에 남은 컴퓨터와 5초 넘게 선 연결이 끊기면 다시 건다.
   - 2f1 끝남(`a707f747`): 코어가 놓기와 되돌리기를 하고, 배치판 카드마다 이 컴퓨터·연결됨·오프라인을 준다. 연결됨은 놓은 컴퓨터에만.
   - 2f2a 끝남(`ad47f115`): 놓기 ↑로 고르기, 배치판의 받는 칸과 찬 칸, 빈 칸을 누르면 놓기, 되돌리기 ↶.
   - 2f2b 끝남(`5f79ef64`): 이웃 카드 사이 연결선(domain `Desk::joins`, live는 두 끝이 모두 오프라인이 아닐 때).
   - 배치판의 나머지 동작(고르기와 상세 패널, 찬 칸의 토스트, 끌어서 놓기, 옮기기·밀기, 빼기)은 써 볼 수 있게 하는 것이 먼저라 아래 4번 "미룬 것"으로 옮겼다. 놓기와 되돌리기로 배치는 이미 된다.
   - 2f3 끝남(이번 커밋): 배치판에 놓은 컴퓨터의 연결됨·연결 끊김 알림(창 안 알림 카드, OS 배너), 시작 5초 안은 조용히. 이로써 2f 믿음(놓은 지문만 믿는다)이 끝났다.
   - 2g 저장: `burrow-store`가 신원(키)과 믿은 지문을 데이터 폴더에 소유자만 읽게 둔다. 한 번 믿은 컴퓨터는 다음부터 바로 들인다.
   - 2h 핸드셰이크 내용(버전, 배치판 rev와 해시, 조종 중, 할 수 있는 것)과 keep-alive 지연으로 툴바·디버그 창의 사실을 채운다. 시작 단추(꾹 누르기 커서와 함께)로 공유를 켜고 끈다.
2. 3단계 마우스·키보드: 배치판의 가장자리를 넘으면 마우스와 키보드가 상대 컴퓨터로 넘어간다. 여기까지 되면 번들로 써 볼 수 있다. 실제 컴퓨터 두 대로 하는 시험과 OS 권한 창(macOS 손쉬운 사용·입력 모니터링)은 사람이 한다.
3. 4단계 클립보드. 여기까지 되면 첫 미리보기 `v2.0.0-next.1`이다(`PLAN.md` 버전과 브랜치).
4. 마우스·키보드를 써 볼 수 있게 된 뒤로 미룬 것:
   - 배치판의 나머지 동작(시안 `LayoutView.svelte`, `desk.svelte.ts`):
     - 배치판 카드를 누르면 고르고, 상세 패널이 고른 컴퓨터를 보인다. 시안 `place()`는 놓은 컴퓨터를 고른다. 주소는 연결에서, 암호화는 연결의 키 교환에서 온다.
     - 고르는 중 찬 칸을 누르면 토스트 "<칸> is taken by <이름>."(시안 `refuse`). 토스트에 창의 자리를 준다.
     - 끌어서 놓기(선반에서 배치판으로), 카드 옮기기(끌기, 바꾸기)와 화살표로 밀기. 코어 `Msg`와 domain 규칙으로 한다.
     - 빼기(묻는 창).
     - 연결됨·끊김 알림을 누르면 시안은 Desk 화면을 열고 그 카드를 고르며 포커스를 준다. 지금은 Desk 화면만 연다(`NoticeScreen::press`, OS 배너도 같다).
   - 걸기마다 번호: 잊었다가(`NearbyGone`) 5초 안에 다시 들은 컴퓨터에 같은 주소로 걸면, 앞서 건 것의 늦은 `Unreachable`이 새 걸기를 다음 주소로 넘겨 같은 쪽에서 건 둘이 함께 설 수 있다. 두 컴퓨터가 서로 다른 것을 남기면 둘 다 닫히고, 서자마자 닫혀 다시 걸지도 않는다(선반에서 다시 들려 `Updated`가 와야 건다). 드물어서 미룬다. 고치려면 코어가 걸기마다 번호를 매기고 transport가 `Unreachable`과 건 쪽의 `Connected`에 그 번호를 돌려준다(포트가 바뀐다).
   - Linux의 동작 줄이기(`app::motion`의 Linux 갈래): xdg 데스크톱 포털 Settings의 `org.freedesktop.appearance` `reduced-motion`을 ashpd(`Settings::reduced_motion`, `receive_reduced_motion_changed`)로 읽는다. ashpd 0.13·0.14는 GPUI의 Linux 플랫폼을 따라 이미 lock에 있다. 비동기라 GPUI 실행기에서 돌린다.
   - 1단계에 남은 것: 막혔을 때 `Discovery`가 `PermissionNeeded`를 돌려주게 한다. 지금은 모든 실패가 `Failed`이고, macOS 권한 거부는 데몬 안의 전송 오류로만 보인다(mdns-sd `monitor()`의 `DaemonEvent::Error`에서 가려낼 수 있는지 먼저 확인). 진짜 거부로 확인하려면 사람이 시스템 설정에서 Burrow Dev의 로컬 네트워크를 껐다 켠다.

남겨 둔 것: 켤 때 GPUI가 "RefCell already borrowed" 오류를 한 줄 남긴다. `open_window` 안에서 style mask를 바꾸면 AppKit이 그 자리에서 크기 바뀜을 보내는데, 그때 GPUI가 App을 빌리고 있다. 그 크기 바뀜 하나만 버려지고 창은 맞게 그려진다. App을 빌리지 않은 때로 옮기면 첫 프레임에 제목 줄이 비칠 수 있어 그대로 뒀다.

미리보기 태그 전에 번들에서 손으로 볼 것(테스트 플랫폼은 못 본다): 디버그 창이 다른 창 위에 뜨고, 다른 앱이 앞에 와도 숨지 않고, 머리 줄로 끌리고, 닫기 단추를 누르면 끌리지 않고 닫히는지. 창이 열렸을 때 그 안에서 포인터 색 바뀜과 Tab·Enter가 되는지. 새 고리의 sweep이 돌고, 시스템 설정에서 동작 줄이기를 켜고 Burrow로 돌아오면 sweep과 알림의 미끄러짐이 멈추는지(macOS, Windows).

## 그리기만 한 컨트롤

시안대로 그렸지만 아직 동작이 없는 것. 누를 수 없고 포커스를 받지 않으며 접근성에는 비활성으로 나온다. 동작을 들이는 단계가 이어 붙이고 여기서 지운다.

- 툴바의 시작 단추(`app::window::ToolbarView`): 시안은 꾹 눌러 켜고 끈다. 2단계에서 코어의 공유와 함께 잇는다. 그때 `Running::On`의 `expect(dead_code)`도 지운다.
- 꾹 누르기 커서(`app::window::HoldCursorView`): 시작 단추를 이을 때 단다. 시안은 포인터가 꾹 누르기 단추 위에 오면 시스템 커서 대신 이 고리를 포인터 자리(고리 가운데)에 띄우고, 누르는 동안 호가 800ms에 고르게 차며, 일찍 놓으면 150ms ease-out으로 비며 사라지고, 키보드(Space·Enter)로 누르면 단추 가운데에 띄운다. 그때 `cfg(debug_assertions)`를 지운다.
- 배치판 카드(`pages::desk` `BoardCardView`): 시안은 누르면 고르고, 끌면 옮기고, 화살표로 한 칸씩 민다. "미룬 것"의 배치판 동작에서 잇는다. 상태(이 컴퓨터·연결됨·오프라인)는 이미 코어에서 온다.
- 고르는 중 배치판의 찬 칸(`pages::desk` `BoardView`의 `taken_cell`): 시안은 누르면 토스트 "<칸> is taken by <이름>."를 띄운다. 시안처럼 비활성으로 보고하고 Tab에 닿지 않으며, 포인터가 오면 어두운 막과 X는 보인다. "미룬 것"의 배치판 동작에서 토스트와 함께 잇는다.
- 상세 패널의 빼기 단추(`pages::desk` `InspectorView`): 시안은 묻고 나서 고른 컴퓨터를 선반으로 돌려보낸다. 3단계에서 잇는다. 시안처럼 이 컴퓨터일 때는 흐리다(0.45). 시안은 흐린 단추에도 포인터가 오면 툴팁 "Remove"를 위에 띄우는데, 그리기만 하는 동안은 띄우지 않는다.
- 디버그 창의 지문 복사 단추(`pages::debug` `DebugView`): 시안은 이 컴퓨터의 지문을 클립보드에 넣고 체크 아이콘을 1.5초 보인다. 코어가 지문을 줄 때 `Msg` → `Effect` → `Clipboard` 포트로 잇는다.
- 토스트와 묻는 창(`shared::ui::toast`, `shared::ui::ask_dialog`): 띄우는 동작(포트 바꾸기, 빼기, 칸이 찼음)을 이을 때 창에 자리를 준다. 토스트는 창 안쪽 아래에서 56px 위 가운데에 떠서 200ms에 나타나고 2.6초 뒤 사라지며 누를 수 없다. 묻는 창은 창 가운데에 뜨고 창을 덮는 막(black 55%, 새 토큰, 창의 깎인 모양을 따름)을 깔고, 처음 포커스는 Cancel, Escape는 Cancel이다. 단추에 포인터가 오면 Cancel은 테두리가 글자색, 예 단추는 accent-hover. 그때 `shared::ui`의 `cfg(debug_assertions)`를 지운다.
- Log의 복사 단추(`pages::log` `LogView`): 시안은 기록을 클립보드에 넣고 체크 아이콘과 "Copied"를 1.5초 보인다. 왼쪽 툴팁(`Tip at="left"`, 아직 `TipAt`에 없다)도 단다. 코어가 기록을 내보낼 때 잇는다(`PLAN.md`의 로그 파일과 함께). 그때 Log 패널의 줄도 코어에서 받고, 줄이 많아질 때 패널을 어떻게 미는지 정하고, 시안 spec "copying the log keeps the log still"을 옮긴다.
- Settings의 컨트롤(`pages::settings` `SettingsView`, `shared::ui::toggle::Toggle`):
  - 포트 라디오와 포트 칸은 2단계에서 잇는다. 시안은 바꾸기 전에 묻는다.
  - 숫자 칸 둘과 스위치 넷은 그것을 쓰는 기능과 `Store`가 올 때 잇는다.
  - 그때 할 일:
    - Screen과 Actions를 만든다.
    - `PortLook::Auto`·`Manual`의 `expect(dead_code)`를 지운다.
    - 지금 View에 있는 시안의 규칙(클립보드를 나누지 않으면 크기 알림 스위치가 흐리다)을 코어로 옮긴다.
    - 시안 spec의 설정 테스트 셋을 옮긴다: 스위치는 바로 적용, 크기 알림 스위치는 나눌 때만, 포트는 묻고 적용.

## 사람이 정할 것

- 배포용 macOS 서명과 공증. 개발 번들은 키체인의 Apple Development 신원으로 서명한다(`security find-identity -v -p codesigning`에서 골라 `BURROW_SIGN_IDENTITY`에 준다. 이름과 해시는 저장소에 적지 않는다).
- Dock 아이콘은 로고 그대로라서 macOS가 둥근 사각 회색 판 안에 넣어 보인다. 판까지 채운 아이콘을 따로 그릴지. Windows 작업 표시줄 아이콘을 언제 넣을지.
- 상대만 나를 배치판에 올렸을 때 이 컴퓨터에 무엇을 보여 줄지, 지문을 눈으로 맞춰 보게 할지(`PLAN.md` §1).
- OS 권한이 막혔을 때의 화면, Linux 트레이 아이콘.
- `--headless`일 때 알림을 어디로 보낼지.
- Svelte 시안(`design/`)도 FSD 구조로 옮길지. 지금은 명세라서 그대로 둔다.
- 1.x 기능 중 무엇을 2.0에 넣을지, Windows 로그인·UAC 서비스를 언제 넣을지(`PLAN.md` §6).
- 입력 지연 목표치.
- Linux와 다른 시스템의 OS 아이콘. 시안(`design/src/lib/os.ts`)은 macOS가 아니면 모두 Windows의 네 칸을 그리고, 1c는 그대로 옮겼다.

## 하지 말 것 (해 봤다가 안 된 것)

- GPUI는 숨긴 창에 프레임을 주지 않고, 보이지만 활성이 아닌 창은 약 30fps로 줄인다. 처음부터 보여야 할 것을 애니메이션으로 띄우면 숨긴 창에서는 안 보인다(시제품 `--notice`에서 겪음).
- macOS `osascript display notification`은 종료 코드 0이어도 배너가 안 뜰 수 있다. GPUI `show_system_notification`은 앱 번들 밖에서 조용히 버려진다. OS 알림은 `set_app_identity`와 서명된 `.app`으로 확인한다.
- `plate`는 선을 자리 없이 상자 가장자리에 그린다. 시안에서 `border` 상자 안의 십자(Marks)는 바깥에서 7px이니 `draw::marks_inside_plate`로 둔다. `mark`를 그 상자에 바로 두면 1px 바깥이다.
- `Theme`은 `Hsla` 16개, 256바이트라 값으로 넘기는 clippy 한도(`large_types_passed_by_value`, 256)에 꼭 맞는다. 밝음·어둠이 같은 색은 필드가 아니라 연관 상수(`Theme::VEIL`)로 둔다. 모양마다 다른 토큰이 더 필요하면 clippy 한도를 넓히지 말고 `Theme`을 참조로 넘기게 바꾼다.
- 앱에 묶은 글꼴은 쓰는 굵기만 있다: Chakra Petch 600, JetBrains Mono 400·500, Inter Tight 500. 다른 굵기를 쓰면 GPUI가 조용히 다른 글꼴로 그린다. 그때는 파일을 더하고 `FONTS` 테스트에 넣는다.
- GPUI 테스트 플랫폼의 `start_window_move`는 구현되지 않아 패닉한다. 끌기 손잡이를 누르는 테스트는 쓰지 않는다. 손잡이와 단추가 형제인지는 자리로 본다.
- `plate`를 깐 상자에 `border_1()`을 쓰면 plate는 테두리 안쪽 상자를 채워 1px씩 줄어든다. 시안의 1px 테두리는 그 몫을 padding으로 두고 plate가 선을 그리게 한다.
- `명령 | tail`로 종료 코드를 가리지 않는다. 서식 오류가 커밋에 들어간 적이 있다.
- git 명령을 동시에 돌리지 않는다(`index.lock` 충돌).
- tokio `Handle::block_on(tokio::time::timeout(..))`처럼 타이머를 `block_on` 밖에서 만들면 "no reactor running"으로 패닉한다. `block_on(async { timeout(..).await })`로 안에서 만든다.
- 한 `Wire`에 코어 여럿을 기다리지 않고 띄우는 테스트에서 어느 코어가 범위의 첫 포트를 잡는지는 경쟁이다. 포트 번호를 기대하려면 앞 코어의 `listening_on()`을 기다린 뒤 다음 코어를 띄운다(Windows CI에서 순서가 뒤집혔다).
- `reuse`는 PATH에 없다. `uvx --from 'reuse[charset-normalizer]' reuse lint`로 돌린다. gitignore된 폴더는 건너뛴다.
- 시안 밖에서 Playwright 스크립트를 돌릴 때는 `NODE_PATH=design/node_modules`.
- 의존은 쓰는 단계에 넣는다. cargo 1.100은 쓰지 않는 의존과 쓰지 않는 `[workspace.dependencies]` 항목을 경고하고, `cargo deny`는 쓰지 않는 git 허용을 경고한다.
- GPUI를 들이면 `cargo deny`가 중복 버전 경고를 길게 낸다(gpui 아래의 `thiserror` 1·2 등). 경고일 뿐 실패가 아니다.
- 디버그 빌드에만 쓰는 것(Library와 그것이 쓰는 다시 내보내기)은 `#[cfg(debug_assertions)]`로 감싼다. 안 그러면 릴리스 빌드만 경고를 내는데, `check.sh`는 릴리스를 빌드하지 않아 모른다. 그런 것을 고쳤으면 `cargo build -p burrow-ui --release`로 확인한다.
- `#[gpui::test]`의 애셋 소스는 `()`라서 아이콘이 그려지는지는 테스트가 보지 못한다. 아이콘 파일은 `Assets.load` 테스트로, 모습은 Library에서 눈으로 본다.
- gpui의 `debug_selector`는 테스트(debug + `test-support`)에서만 기록된다. `aria_label`은 `.id(...)`가 있는 요소에만 붙는다.
- CI에는 macOS가 없다. 푸시 전에 이 Mac에서 `scripts/check.sh`와 `cargo nextest run --workspace --locked --run-ignored only --no-tests=pass`를 돌린다. 건너뛰면 macOS는 아무도 확인하지 않는다.
- `gh`에는 기본 저장소가 정해져 있지 않아서 upstream(deskflow)을 볼 수 있다. `gh run list` 같은 명령에는 늘 `-R bunny-holes/burrow`를 붙인다.
- mdns-sd 주소를 `IpAddr`로 바꾸면 IPv6 링크 로컬 주소의 범위(scope id)가 사라진다. 2단계에서 `fe80::`로 연결하려면 범위를 함께 넘겨야 한다.
- 아키텍처 픽스처를 새로 만들 때는 깨끗한 domain·app·`burrow-ui`를 함께 둔다. 빠지면 그것을 읽는 규칙이 "읽은 것 없음"으로 끼어들어, 픽스처가 제 규칙 하나로만 깨지지 않는다.
- UI 규칙은 문법이 아니라 글자를 줄마다 훑는다. 코드 뒤 주석이나 문자열 속 `crate::app`·`rgb(`도 위반으로 잡히고, `super::` 경로는 보지 않는다. 오탐이 나면 코드를 돌려 쓰지 말고 `ui_rules.rs`를 고친다.
- GPUI 테스트에서 다른 스레드(진짜 코어 루프)가 채널로 전경 작업을 깨우면 먼저 `cx.executor().allow_parking()`을 부른다. 테스트 스케줄러는 기본이 결정적이어서 바깥 스레드를 기다려 주지 않는다.
- `burrow-ui`는 `#![deny(unsafe_code)]`다. `forbid`는 `#[expect]`로 열 수 없어서, OS를 부르는 함수 하나에만 `#[expect(unsafe_code, reason = …)]`를 단다.
- 코어 스레드를 `join`하는 gpui 테스트(`pressing_close_ends_the_core`)는 실패하면 끝나지 않는다. nextest 시간 제한은 두지 않았다. 테스트가 멈추면 그것부터 본다.
- 이 Mac의 디스크 여유는 2026-12-10에 약 75GiB였다. 빌드가 `ENOSPC`로 멈추면 이 저장소의 빌드 산출물(`target`, `design/gpui/target`)만 `cargo clean`으로 비운다. 다른 세션의 scratchpad나 `~/Library/Caches`는 건드리지 않고 사람에게 알린다. 1j 때 `design/gpui/target`을 비웠으니 시제품은 다시 빌드해야 한다.
- GPUI 애니메이션은 `background_executor().now()`로 시간을 잰다. 테스트에서 `advance_clock`으로 중간 값까지 볼 수 있다.
- GPUI에는 Tab 기본 묶음이 없다. 포커스를 옮기는 동작은 전역(`cx.on_action`)으로 두고 `cx.active_window()`에 `cx.defer`로 돌린다: 아무것도 포커스되지 않은 창에서는 뿌리 뷰의 `on_action`까지 동작이 오지 않고, 동작이 도는 동안에는 그 창을 `update`할 수 없다.
- 포커스된 요소의 `on_click`(`ClickEvent::Keyboard`)은 Enter·Space를 뗄 때 불린다. 테스트는 `simulate_keystrokes` 뒤에 `KeyUpEvent`를 따로 보낸다.
- 알림을 누르면 닫히는 중(`Leaving`)에 포커스가 선반으로 옮겨 가 알림의 focus-out이 뒤늦게 온다. 그 때문에 떠나는 타이머를 지우지 않게 `NoticeScreen::wait_to_close`는 `Arriving`일 때만 손댄다.
- 알림의 미끄러짐(`with_animation`)은 실제 시간으로 돌아 gpui 테스트가 멈춰 세우지 못한다. 알림의 자리를 재는 테스트는 `cx.update(|cx| cx.set_reduce_motion(true))`로 움직임을 꺼서 끝 자리를 정확히 잰다.
- gpui `svg()`는 부모의 글자색을 이어받지 않는다. 아이콘마다 `text_color`를 준다(안 주면 아이콘이 안 그려진다).
- 터미널에서 띄운 bin은 활성이 되지 않아 다른 창 뒤에 뜬다. 눈으로 볼 때는 창을 앞으로 가져온다.
- `screencapture`는 화면 전체(사람의 다른 창까지)를 찍는다. 찍었으면 보고 바로 지우고, 저장소나 바깥에 내보내지 않는다. 시안 비교는 창 하나만 찍거나(`-l <창 id>`) 헤드리스로 그린다.
- 루프에서 앱을 띄워 볼 때는 디버그 빌드의 `--library`만 띄운다(코어와 mDNS가 없어 권한 창이 뜨지 않는다). desk와 번들 앱은 사람이 보고 있을 때만, 띄운 것은 pid로 끈다.
- 시안의 표본(studio-mac, desk-pc, 3 ms, 192.168.0.21 같은 것)을 앱 화면에 넣지 않는다. 표본은 Library 이야기에만 쓴다.
- `gpui_platform`의 기본 기능 `multithreaded`는 wasm용이라 껐다.
- `deny.toml`은 git 출처를 하나도 허용하지 않는다(`unknown-git = "deny"`). git 의존을 들이면 `cargo deny`가 막는다.
- macOS의 bash는 3.2다. `set -u`에서 빈 배열을 펼치면 오류라서 `${a[@]+"${a[@]}"}` 꼴로 쓴다. `scripts/bundle-macos.sh`는 CI가 돌리지 않으니 고쳤으면 이 Mac에서 `shellcheck`와 한 번 돌리기로 확인한다.
- 번들 앱은 사람이 보고 있을 때만 켠다. 로컬 네트워크·알림 권한 창이 사람의 화면에 뜬다. 이 Mac에는 1.x Burrow가 같은 번들 ID로 설치돼 돌고 있으니, 개발 인스턴스는 늘 pid로 찾고 끈다. 이름이나 번들 ID로 다루면 1.x를 건드린다.
- macOS에서 창의 style mask를 바꾸면 first responder가 창으로 간다. GPUI 뷰로 되돌리지 않으면 키 누름은 key equivalent로만 오고 뗌은 오지 않는다. gpui 테스트는 AppKit을 거치지 않아 못 잡으니, 창 틀을 고쳤으면 번들에서 Enter·Space로 확인한다.
- System Events의 `keystroke`는 한글 입력 상태에서 다른 키를 보낸다(Cmd-Q가 안 되는 것처럼 보였다). `key code`로 보낸다.
- 글꼴은 부분 문자열로 맞춰 보지 않는다. OS는 typographic family(nameID 16)로, 없으면 nameID 1로 찾는다. 굵은 판 파일에 16이 없으면 family가 "Chakra Petch SemiBold"가 되고 GPUI는 말없이 다른 글꼴을 쓴다.
- ttf-parser는 유지보수가 끝나 `cargo deny`가 막는다(RUSTSEC-2026-0192). 글꼴을 읽을 때는 skrifa를 쓴다.
- 알림 센터를 찍으면 사람의 위젯(일정 같은 것)까지 찍힌다. 배너는 접근성 트리로 확인하고, 찍어야 하면 그 창만 찍는다.
- Windows PC에 ssh로 들어가면 세션 0이라 GUI 앱이 사람의 화면에 뜨지 않는다. `schtasks /Create … /IT`로 작업을 만들고 `/Run`으로 사람의 세션에서 켠다. 세션 0의 `taskkill`(/F 없이)은 그 창을 닫지 못하니, 닫기도 같은 방법으로 세션 안에서 `CloseMainWindow()`를 부른다. 작업 스케줄러에는 `pwsh`가 PATH에 없어서 `powershell.exe`를 쓴다. 시험이 끝나면 만든 작업, 방화벽 규칙, 보조 파일을 지운다.
- Windows 토스트가 떴는지는 사람의 세션에서 `ToastNotificationManager.History.GetHistory(<AUMID>)`로 Burrow 것만 읽는다. 다른 앱의 알림은 읽지 않는다. 창을 찍을 때도 Burrow 창의 사각형만 찍는다.
- 그 PC의 LAN 어댑터는 Public 프로필이라 방화벽이 새 실행 파일의 들어오는 UDP를 막는다. 시험 동안 그 실행 파일만 허용하는 규칙을 넣고 끝나면 지웠다. 규칙 없이 어떻게 되는지(허용 창, `PermissionNeeded`)는 아직 보지 않았다.
- Windows 디버그 빌드는 켤 때 `gpui_d3d11`이 DXGI 디버그 인터페이스가 없다는 ERROR·WARN을 남긴다. SDK 디버그 계층이 없을 때 나는 것이라 무시한다.
- macOS 로컬 네트워크 권한 창은 앱 이름으로 `CFBundleName`이 아니라 번들 파일 이름("Burrow")을 쓴다. 디버그 번들도 그 창에서는 "Burrow"로 보인다.
- macOS에서 `gpui_platform::bench_text_system`은 메인 스레드에서만 된다(플랫폼을 만들어서). 테스트에서 CoreText가 필요하면 `gpui_platform_apple::AppleTextSystem::new()`를 직접 쓴다. `HeadlessAppContext`와 `gpui_platform::current_headless_renderer`(Metal)는 nextest의 테스트 스레드에서 된다.
- 헤드리스 그림에서 테스트 포인터는 창의 (0,0)에 있어서 거기 놓인 것이 hover로 그려진다. 찍기 전에 창 밖으로 `MouseMove`를 보낸다. 애니메이션은 테스트 시계를 따르니 `advance_clock` 다음 `window.draw`로 다시 그려야 끝 모습이 찍힌다.
- GPUI는 `request_measured_layout`이 돌려준 크기를 기기 픽셀로 올림한다(배율 2면 0.5px 단위). 직접 만든 엘리먼트의 크기를 테스트할 때는 올림한 값까지 허용한다. 글리프는 정확한 자리에 그려진다.
- `TextStyle::line_height_in_pixels`는 반올림한다. 시안의 13.8px 같은 줄 높이는 `line_height.to_pixels(font_size, rem)`로 읽는다.
- `#[gpui::test]`의 텍스트 시스템(GPUI 0.3.0의 `NoopTextSystem`)은 어느 OS에서나 모든 글자를 0.6em 너비로 놓는다. 그래서 툴팁처럼 글이 든 상자의 너비는 실제 글꼴과 다르다. 실제 글꼴의 너비가 필요한 테스트는 macOS에서 `TestAppContext::build_with_text_system`에 `gpui_platform_apple::AppleTextSystem`을 준다.
- GPUI는 눌러도 포커스를 옮기지 않는다. 시안의 단추처럼 누르면 포커스를 받아야 하는 컨트롤은 `on_click`에서 직접 `focus`한다. 포커스가 없는 창에서도 되어야 하는 키는 `keymap`의 전역 action으로 두고 활성 창을 `downcast::<Root>()`로 읽는다.
- hover 모양은 Library 이야기의 `pointer`로 찍어 시안의 `hover` 샷과 나란히 본다. 그림은 포인터를 먼저 옮기고 `SETTLE`만큼 시계를 넘긴 뒤 찍는다.
- GPUI의 `debug_a11y_tree_json`에는 disabled가 나오지 않고, 테스트 플랫폼은 받은 접근성 트리를 버린다. 역할·이름·값·설명은 JSON으로 보고(`simulate_accessibility_activation` 다음), disabled는 요소의 `write_a11y_info`를 `accesskit::Node`에 불러 본다.
- `vp dev`는 node 자식 프로세스를 띄운다. `vp`만 끄면 서버가 남으니 프로세스 묶음째 끈다.
- 시제품에 pedantic을 켜면 경고가 153개 나온다. 그래서 pedantic은 허용 목록과 함께 켠다. 목록을 넓히기 전에 코드를 고친다.
- GPUI 요소의 `aria_label`은 역할(`.role(...)`)이 없으면 접근성 트리에 노드가 생기지 않아 화면 읽기 프로그램에 닿지 않는다.
- `Cargo.lock`에 ring과 x509-parser가 이름으로 들어 있지만 빌드되지 않는다. `cargo tree -p burrow-net -e normal -i ring --target all`에는 quinn-proto의 wasm 전용 의존만 보인다. ring을 실제로 끌어오는 의존(quinn 기본 기능 같은)은 들이지 않는다.
- quinn의 `__rustls-post-quantum-test` 기능은 `rustls/prefer-post-quantum`을 거쳐 quinn의 `rustls` 기능(= `rustls-ring`)까지 켜서 ring이 빌드된다. 협상된 키 교환을 읽으려면 quinn-proto를 직접 의존으로 두고 같은 이름의 기능만 켠다. `Connection::handshake_data()`는 연결이 선 뒤에만 부른다(그 전에는 quinn 안의 `expect`가 터질 수 있고, 릴리스는 `panic = "abort"`다).
- Windows는 다른 소켓이 IPv6 전용으로 쥔 포트(std `UdpSocket::bind("[::]:p")`, Windows의 기본은 v6 전용)에도 이중 스택 bind를 허락한다. 그래서 "남이 쥔 포트" 테스트는 이중 스택 소켓으로 쥔다. IPv4나 IPv6 하나로만 그 포트를 쥔 다른 프로그램이 있으면 Windows에서는 Burrow가 그 포트를 같이 잡을 수 있다(1.x와 Deskflow는 TCP라 겹치지 않는다).
- Transport 계약은 47800–47899, 어댑터 테스트는 47900–47949에서 듣는다. 자동 범위(24800–24809)를 쓰면 이 컴퓨터에서 도는 Burrow에 걸리고, 동시에 도는 테스트가 열 개를 금방 다 쓴다.
- aws-lc-sys는 이 Mac에서 Windows 타깃의 C를 빌드하지 못한다(`stdlib.h` 없음). 그래서 `burrow-net`의 Windows clippy는 Mac에서 돌릴 수 없고 Windows CI가 확인한다.
- `motion::follow_reduced_motion`은 테스트 빌드에서 OS를 읽지 않는다(개발자의 설정이 테스트 결과를 바꾸지 않게). 줄인 움직임이 필요한 테스트는 `set_reduce_motion`을 직접 부르고, 읽기는 `follow`에 가짜 읽기를 줘서 본다.
- GPUI는 `reduce_motion`이면 반복 애니메이션을 시작 모습으로 멈춘다. 시안의 멈춘 모습이 다르면 `with_animation`을 빼고 직접 그린다(`NewRing`). Library 그림(`story_pictures`)은 시안 그림처럼 줄인 움직임으로 그린다.
- 시안의 Tailwind 클래스로 Playwright 선택자를 만들 때는 몇 개에 맞는지 먼저 본다. `svg.-rotate-90`은 꾹 누르기 커서 말고 화살표 아이콘 셋에도 맞았다.
- `border_1`인 요소의 absolute 자식은 테두리 안쪽에서 잰 자리에 놓인다. 테두리 상자 바깥에 그려야 하는 포커스 링은 −1px 넓힌 상자에 넣는다(선반 단추).
