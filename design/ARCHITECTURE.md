# Burrow 2.0 아키텍처

`AGENTS.md`의 규칙이 왜 그런지, 무엇을 조사해서 정했는지 적는다. 화면은 `design/`의 Svelte 시안이 명세이고 `design/gpui/`가 GPUI로 된다는 증거다. 앱이 할 일은 `PLAN.md`에 있다. 조사일: 2026-12-09.

## 1. 방향

- **네 가지 원칙.** 클린 아키텍처(크레이트를 고리로, 의존은 안쪽으로), 헥사고날(포트와 어댑터), Feature-Sliced Design 2.1(`burrow-ui` 안), 클린 코드(모듈 안). 원칙마다 맡는 곳과 깨지면 잡는 검사가 따로 있다(`AGENTS.md` 첫 표). 어느 쪽인지 애매하면 그 부분을 맡은 원칙이 정한다.
- **Deskflow와 갈라선 새 Rust 앱.** 1.x(Deskflow 포크)를 고쳐 쓰지 않는다. C++ 코어를 어댑터로 부리는 중간 단계도 두지 않는다. 버릴 코드를 만들지 않기 위해서다.
- **모듈러 모놀리스.** 실행 파일 하나, 프로세스 하나. 창·트레이·코어가 같이 돈다. 경계는 프로세스가 아니라 크레이트와 트레이트다. 그래서 IPC 프로토콜도, 권한을 두 번 받는 일도 없다. 예외는 나중에 둘: Windows 로그인 화면·UAC용 작은 서비스, 창 없는 `--headless` 모드(같은 바이너리).
- **GPL-3.0-or-later.** GPUI(Apache-2.0), rustls·aws-lc, lan-mouse 크레이트(GPL-3.0-or-later)를 모두 함께 쓸 수 있다(§7).
- **진짜로 도는 조각으로 키운다.** 1. 근처 찾기 → 2. 연결 → 3. 마우스·키보드 → 4. 클립보드. 조각마다 같은 앱이 실제로 동작한다. 4까지 되면 첫 미리보기.

## 2. 구조: 클린 아키텍처 고리 + 헥사고날

```
burrow (bin): 조립만 한다
│
├─ burrow-ui (GPUI, 트레이) ──Msg──▶ burrow-app ◀──결과── 어댑터들: burrow-net, -discovery, -input, -clipboard, -store
│        ▲                        update(state, msg) → effects
│        └──── 상태 스냅숏 ────────  포트 트레이트
│                                     │
│                                burrow-domain (순수)
└─ burrow-testkit: 모든 포트의 가짜 + 계약 테스트
```

- **도메인 (burrow-domain)**: 배치판, 선반, 컴퓨터, 레이아웃 rev, 조종권, 화면 가장자리 판정, 알림 규칙. I/O, 시계, 난수, 비동기 런타임, GPUI 없음. 시각과 id는 인자로 받는다.
- **애플리케이션 (burrow-app)**: `State`, `Msg`, `update(&mut State, Msg) -> Vec<Effect>`. 결정은 전부 여기서, 순수 함수로. `Effect`는 "이 컴퓨터에 포인터 보내기", "OS 알림" 같은 할 일 목록이고, 실행기가 포트를 불러 처리한 결과를 다시 `Msg`로 넣는다. 포트 트레이트도 여기 있다.
- **어댑터**: 번역만 한다. 결정이 들어가면 앱 계층으로 옮긴다.
- **UI (burrow-ui)**: 상태를 그리고 메시지를 보낸다.
- **조립 (burrow)**: 어떤 어댑터를 쓸지 고르고 잇는다.

의존은 안쪽으로만: domain ← app ← adapters, ui ← bin. Cargo 의존성이 강제한다. 아키텍처 테스트(`burrow-testkit`)가 모든 `crates/*/Cargo.toml`을 읽어 표에 없는 의존을 막는다. domain·app에는 I/O, 시계, 난수, 비동기 런타임, GPUI, OS 크레이트가 없다.

### 포트

| 포트             | 하는 일                                               | 어댑터 크레이트                                   | 가짜                                       |
| ---------------- | ----------------------------------------------------- | ------------------------------------------------- | ------------------------------------------ |
| `Discovery`      | 근처 컴퓨터 찾기·알리기                               | burrow-discovery (mdns-sd)                        | 목록을 손으로 넣는 가짜                    |
| `Transport`      | 연결, 핸드셰이크, 지문, 입력·배치판·클립보드 주고받기 | burrow-net (quinn + rustls)                       | 메모리 안 연결: 한 테스트에 컴퓨터 여러 대 |
| `InputCapture`   | 이 컴퓨터의 마우스·키보드 잡기, 가장자리에서 가두기   | burrow-input (lan-mouse `input-capture` + 보강)   | 이벤트를 주입하는 가짜                     |
| `InputEmulation` | 넘어온 입력을 이 컴퓨터에 넣기, 커서 숨기기           | burrow-input (lan-mouse `input-emulation` + 보강) | 받은 이벤트를 기록하는 가짜                |
| `Clipboard`      | 읽기·쓰기·바뀜 감지                                   | burrow-clipboard (arboard)                        | 메모리                                     |
| `Store`          | 설정·배치판·믿은 지문 저장                            | burrow-store (toml_edit + etcetera)               | 메모리                                     |
| `Notifier`       | 창이 뒤에 있을 때 OS 알림                             | burrow-ui (GPUI `show_system_notification`)       | 기록                                       |
| `Clock`          | 지금 시각, 타이머                                     | 시스템 시계                                       | 손으로 돌리는 시계                         |

### 두 개의 루프

- **코어 루프** (`burrow_app::run`, 보통 스레드 하나): `Msg` 채널 하나에서 받아 `update`를 부르고, 나온 `Effect`를 포트에 넘긴다. 포트는 바로 돌아온다. 비동기 일이 필요한 어댑터(burrow-net)는 그 일을 자기 안에서 한다. bin이 tokio 런타임 하나를 만들어 `Handle`을 그 어댑터들에 넘긴다. 그래서 domain·app에 비동기 런타임이 없고, 포트 시그니처에도 tokio 타입이 없다.
- **UI 루프** (GPUI): `update`가 상태를 바꿀 때마다 `Snapshot`을 받아 마지막 것을 그리고, `Msg`를 보낸다. 포인터는 렌더링을 기다리지 않는다.
- 핫 패스(잡기 → 가장자리 판정 → 보내기 → 넣기)는 할당 없이 짜고 criterion으로 잰다. 코어 스레드를 한 번 건너는 비용이 재어서 문제가 되면 그때 핫 패스만 따로 뺀다.
- mdns-sd는 자기 스레드와 flume 채널로 돌아서 그대로 맞는다. 입력 잡기는 OS마다 자기 스레드가 필요하다(macOS 이벤트 탭 런루프, Windows 저수준 훅의 메시지 루프: 1초 안에 돌려주지 않으면 Windows가 훅을 조용히 뗀다).

### UI 안: Feature-Sliced Design 2.1

코어는 포트로 바깥과 만나지만, UI는 화면 단위로 자란다. 그래서 `burrow-ui`의 모듈은 FSD 2.1로 나눈다.

- 층(위 → 아래): `app`(창, 테마, 단축키, 트레이, OS 알림, 루트 뷰) → `pages`(화면마다 하나: `desk`, `settings`, `debug`) → `widgets` → `features` → `entities`(예: `computer`의 카드와 고리) → `shared`(업무 낱말이 없는 것: 테마 값, 글꼴, 판·모서리 그리기, 아이콘, 버튼·칸·스위치). `processes`는 FSD가 폐기했다.
- 아래 층만 가져다 쓴다. 같은 층의 조각끼리는 서로 쓰지 않는다. entities끼리 꼭 필요하면 FSD의 `@x`를 `entities::a::x::b` 모듈로 쓴다.
- **페이지 먼저**(2.1에서 바뀐 점): 새 코드는 그것을 쓰는 페이지에 두고 거기서 멈춘다. 두 번째로 쓰는 곳이 생길 때만 아래 층으로 내린다. 우리 "도는 조각으로 키우기"와 같은 생각이다.
- 공개 API: 조각 모듈(`pages/desk.rs`)이 세그먼트(`ui`, `model`, `api`, `lib`, `config`)를 비공개로 두고 필요한 것만 다시 내보낸다. 그러면 조각 안으로 파고드는 걸 Rust 컴파일러가 막는다. 층 방향, 같은 층 금지, "아래 층 조각은 쓰는 곳이 둘 이상"은 아키텍처 테스트가 본다(FSD 린터 Steiger의 규칙을 옮긴 것).
- `model` 세그먼트는 화면 상태(호버, 끌기, 열린 패널)만 쥔다. 배치판·조종·알림 규칙은 `burrow-app`이 스냅숏으로 준다.
- 시제품 옮기기: theme·draw·assets → `shared`, chrome·tray → `app`, Library(부품 모음) → 디버그 빌드의 페이지(이 앱의 스토리), 나머지는 쓰는 페이지에서 시작. Svelte 시안은 명세라서 재배치하지 않는다.

### 역할, 자리, 예외: 왜 이렇게 하나

- **View와 Screen을 나누는 이유는 기계적 경계다.** View(GPUI `RenderOnce`)는 State와 Actions만으로 그려지니 코어 없이 Library와 테스트에서 돈다. Screen(GPUI `Render` 엔티티)은 스냅숏과 `Msg`에 묶여 그렇게 못 돈다. 그래서 Screen에는 로직을 두지 않고, 판단은 `burrow-app`으로, 화면용 변환은 순수 함수(`api`의 표현 변환)로 민다. "업계 관용(container/presentational)이라서"가 근거가 아니다. 그 관용은 원저자가 거둬들였다.
- **표현 변환을 순수 함수로** 두면 화면 로직 테스트가 GPUI 없이 밀리초에 끝난다.
- **배치 사다리**(페이지에서 태어나고, 둘째 사용처가 생길 때만 내려가고, 하나로 줄면 돌아간다)는 FSD 2.1의 "페이지 먼저"와 Steiger의 `insignificant-slice`를 실행 규칙으로 옮긴 것이다. 미리 나누면 경계 판정에 시간을 쓰고, 틀린 경계가 굳는다.
- **상태 거주지 표**는 "이 상태의 정본이 어디인가"를 위에서부터 묻는다. 다른 컴퓨터와 나누거나 재시작 뒤에도 남는 상태가 UI에 있으면, 창이 없는 `--headless`에서 사라진다.
- **바깥 크레이트 허용 목록**은 안쪽 고리로 런타임·OS·GPUI가 새는 것을 `Cargo.toml` 단계에서 잡는다. 넓히는 것은 구조 결정이라 사람에게 묻는다.
- **네트워크는 신뢰 경계다.** KVM은 받은 입력을 이 컴퓨터에 넣는다. 믿지 않은 지문에서 온 입력이 들어가면 그대로 원격 조종이 된다.
- **끄는 길은 기한 있는 예외 하나.** 끄는 길이 여럿이면 꺼진 채 잊힌다. 기한이 지나거나 더는 덮을 위반이 없는 예외는 실패시킨다. 같은 이유로 린트는 `#[allow]`가 아니라 `#[expect(…, reason)]`로만 끈다. `#[expect]`는 더는 걸리지 않으면 경고한다.
- **역할 검토**: 정적 검사는 자리와 이름만 본다. 결정이 맞는 층에 있는지는 읽어야 안다. 그래서 커밋 전에 바뀐 파일을 역할에 비춰 읽고, 확실·추정·미확인을 나눠 적는다.

## 3. 테스트: 싼 곳에 몰아서

| 층               | 무엇을                                                         | 도구                                                                 | 비중                                                       |
| ---------------- | -------------------------------------------------------------- | -------------------------------------------------------------------- | ---------------------------------------------------------- |
| domain, app      | 규칙, `update`, 효과 목록, 가장자리 판정, rev 병합             | `#[test]`, proptest, testkit 가짜                                    | 대부분. 밀리초, GPUI·I/O 없음                              |
| 여러 대          | 컴퓨터 2–3대를 메모리 `Transport`로 한 프로세스에서            | testkit                                                              | 대칭 피어·조종권·끊김 시나리오                             |
| 포트 계약        | 같은 테스트 묶음을 가짜와 실제 어댑터에 모두                   | testkit 계약 묶음                                                    | 포트마다 하나. OS·네트워크가 필요한 건 `#[ignore]`, CI에서 |
| 와이어·파일 형식 | 프로토콜 메시지, 설정 TOML                                     | insta 스냅숏                                                         | 형식마다 몇 개                                             |
| UI               | 클릭 → 메시지, 상태 → 글자·접근성 이름, **아무것도 안 움직임** | `#[gpui::test]`, `TestAppContext`, `VisualTestContext::debug_bounds` | 화면마다 몇 개. Svelte "nothing moves" 테스트를 옮겨 온다  |
| 픽셀             | 주요 화면 몇 장                                                | `HeadlessAppContext::capture_screenshot` + 우리 비교                 | 아주 적게, 일부러 갱신                                     |
| 끝에서 끝        | 실제 두 대                                                     | 수동                                                                 | 미리보기 태그 전에만                                       |

- 하지 않는다: 우리 코드를 mockall로 흉내(가짜가 더 단순하면 가짜), GPUI 자체 테스트, `sleep`.
- 가끔: cargo-mutants를 domain에. 커버리지는 cargo-llvm-cov.
- GPUI 테스트 API는 git main에 있다(crates.io 0.2.2에는 대부분 없다): `crates/gpui/src/app/test_context.rs`, `headless_app_context.rs`, `examples/testing.rs`.

## 4. GPUI 조사

- **crates.io는 멈춰 있다**: `gpui` 0.2.2 (2025-10-22). 그 뒤 main에 9,161 커밋, `crates/gpui`만 712개. `gpui_platform`은 crates.io에 없다.
- **main에 들어온 것**: 플랫폼 분리(`gpui_platform`, #49277), AccessKit 접근성(#56065), OS 알림 `show_system_notification`(#61189), 헤드리스 창·스크린샷 테스트(#45259, #64969, #66344), Linux cosmic-text, Windows D3D11 분리.
- **우리 핀** `9c4be02`은 main보다 1커밋 뒤(그 커밋은 `gpui_web`만 건드림).
- **공식 배포 계획**: Zed 팀이 2026-10-30에 "Zed처럼 주간 배포"를 준비 중이라고 했다(zed-industries/zed discussions #55271). 별도 저장소 zed-industries/gpui는 아직 README뿐("See you in a few weeks.").
- **다른 프로젝트들**: 대부분 커뮤니티 주간 스냅숏 `gpui-pre`(0.3.16 = zed@344bcda)를 쓴다. longbridge/gpui-component는 **gpui-kit**으로 이름이 바뀌었고(22k★, Apache-2.0, 컴포넌트 75개+), `gpui-pre`에 정확히 묶여 있다. 우리 git 핀과 섞으면 서로 다른 `gpui` 타입 두 개가 들어온다.
- **빈 곳과 우회**:
  - macOS가 늘 Titled 창을 만든다 → objc2로 style mask (`gpui/src/chrome.rs`).
  - 글자 간격 없음, div 변형 없음 → 필요하면 직접 엘리먼트.
  - 포인터 숨기기 없음(타이핑 중 숨기기만) → `burrow-input`이 OS 수준에서 숨긴다.
  - 트레이 없음 → `tray-icon` (Linux는 `ksni`도).
  - 뒤에 있는 창은 애니메이션 프레임을 안 그린다.
  - `AnchoredPopup`은 Wayland 전용.
  - 프로토타입은 `gpui_platform`에 `wayland`, `x11` 기능이 빠져 Linux 백엔드가 없었다 → 고쳤다.
- **대안 비교** (요약): iced(MIT, 접근성 없음, 연 1회), Slint(GPL-3/상용, AccessKit), egui(MIT/Apache, 즉시 모드, kittest), Floem(정체), Makepad(드묾), Dioxus Native(알파), Xilem(Apache-2.0, 연 1회). 그림 자유도·다중 창·테스트·접근성을 다 갖춘 건 GPUI뿐이다.
- **결정**: Zed git rev를 전체 SHA로 고정하고 `Cargo.lock`을 커밋한다. 2–4주마다 따로 올린다. gpui-kit은 공식 crates.io 배포가 시작되고 gpui-kit이 그걸 따를 때 다시 본다.

## 5. 라이브러리

| 용도      | 고른 것 (2026-12-09)                                                                                             | 이유                                                                                              | 피할 것                                            |
| --------- | ---------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------- | -------------------------------------------------- |
| UI        | GPUI (zed git 핀)                                                                                                | §4                                                                                                | gpui-pre·gpui-kit과 섞기                           |
| 트레이    | tray-icon (+ ksni)                                                                                               | GPUI에 없음                                                                                       |                                                    |
| OS 알림   | GPUI `show_system_notification`                                                                                  | 3 OS 내장                                                                                         |                                                    |
| 전송      | tokio 1.54 + quinn 0.11 (`rustls-aws-lc-rs`) + rustls 0.23 + rcgen 0.14, 지문 고정                               | X25519MLKEM768 기본. 포인터는 QUIC 데이터그램, 키·버튼·넘김은 신뢰 스트림, 클립보드는 따로 스트림 | quinn 기본값(ring, 양자 내성 없음)                 |
| 근처 찾기 | mdns-sd 0.22                                                                                                     | 순수 Rust, Avahi·Bonjour 없이 3 OS, 런타임 중립                                                   | zeroconf(시스템 데몬 필요)                         |
| 입력      | lan-mouse `input-capture`·`input-emulation` 0.4 + objc2-core-graphics, windows 0.101, ashpd + reis, x11rb, evdev | Wayland(GNOME·KDE·wlroots)까지 되는 부분은 가져오고, 빈 곳(X11 잡기, Windows 로그인 화면)은 직접  | rdev(3년 무배포), rdevin(버려짐), enigo는 시제품만 |
| 클립보드  | arboard 3.7 (+`wayland-data-control`)                                                                            | 가장 널리 씀                                                                                      |                                                    |
| 저장      | serde + toml_edit 0.25 + etcetera 0.11                                                                           | 주석 보존, OS 경로                                                                                | directories(보관됨)                                |
| 직렬화    | 와이어는 postcard + 버전 핸드셰이크, 설정은 TOML                                                                 | 작고 빠름                                                                                         | bincode(RUSTSEC-2025-0141)                         |
| 로그      | tracing, tracing-subscriber, tracing-appender                                                                    | 표준                                                                                              |                                                    |
| 테스트    | cargo-nextest, proptest, insta, cargo-llvm-cov, cargo-mutants, criterion                                         |                                                                                                   |                                                    |
| 품질      | cargo-deny(라이선스 허용 목록), cargo-shear, clippy                                                              | Zed·uv 설정 참고                                                                                  |                                                    |

**lan-mouse 크레이트의 빈 곳** (2026-12-09 확인): 클립보드 공유가 없다(이슈 #105, #459, PR #544 미병합). X11에서는 잡기가 안 되고 넣기만 된다. Windows 로그인 화면·UAC를 못 다룬다(PR #555 미병합). 이 부분은 우리 어댑터가 채운다.

**릴리스 프로필**: Zed처럼 `lto = "thin"`, `codegen-units = 1`, `debug = "limited"`로 시작한다. 할당기는 시스템 것부터, 재 보고 바꾼다. PGO는 나중이다(지연은 OS와 네트워크가 정한다).

**참고할 Rust KVM 프로젝트**: lan-mouse(GPL-3.0-or-later, 5.6k★, UDP+DTLS), oink(GPL-3.0-only, quinn+rustls, SPAKE2 페어링, macOS·Windows), rkvm·mykvm·zerog·HomeKVM(MIT), esparrier(MIT, Deskflow 와이어 프로토콜의 Rust 구현: 1.x와 호환이 필요해지면 참고).

## 6. 1.x와의 관계

- 프로토콜이 다르고 대칭 구조라서 1.x·Deskflow·Input Leap과 섞어 쓸 수 없다. 필요해지면 호환 어댑터를 따로 둔다(esparrier 참고).
- 1.x에서 Burrow가 고친 동작(한글 키, macOS 커서 숨김)은 `PLAN.md` §5에 요구 사항으로 옮겼다. 코드는 옮기지 않는다.

## 7. 라이선스

- **2.0은 GPL-3.0-or-later.** Deskflow 코드가 없는 새 코드라서 저작권자가 정할 수 있다. Burrow 자체 커밋은 모두 본인 계정이다.
- **함께 쓸 수 있는 것**: Apache-2.0은 GPLv3와 맞는다(gnu.org/licenses/license-list.html#apache2, apache.org/licenses/GPL-compatibility.html). 그래서 GPUI, rustls, aws-lc, ring을 쓸 수 있다. MIT, BSD, ISC, Zlib, MPL-2.0, GPL-3.0-or-later(lan-mouse)도 된다. 폰트는 OFL-1.1.
- **안 되는 것**: GPL-2.0-only 코드(Deskflow, 1.x 이력). GPL-3.0-only 코드(oink)는 넣으면 "or later"가 사라지므로 물어보고 쓴다.
- 1.x 릴리스는 GPL-2.0-only 그대로이고, `v1.*` 태그가 그 소스다.
- 2.0 정식 출시 전에 법률 검토를 받는다.

## 출처

- GPUI: https://github.com/zed-industries/zed (main `c6e642c`, 2026-12-09), https://crates.io/crates/gpui, https://github.com/zed-industries/zed/discussions/55271, https://github.com/zed-industries/gpui, https://github.com/longbridge/gpui-kit, https://crates.io/crates/gpui-pre, https://github.com/zed-industries/awesome-gpui
- Rust 크레이트: crates.io API와 각 GitHub 저장소(버전·날짜는 2026-12-09 기준), https://rustsec.org/advisories/RUSTSEC-2025-0141, https://github.com/rustls/rustls/releases
- Feature-Sliced Design 2.1: https://feature-sliced.design/docs/reference/layers, https://feature-sliced.design/docs/reference/public-api, https://feature-sliced.design/docs/guides/migration/from-v2-0, https://github.com/feature-sliced/documentation/releases/tag/v2.1, https://github.com/feature-sliced/steiger
- KVM 프로젝트: https://github.com/feschber/lan-mouse (이슈 #105, #459, PR #544, #555), https://github.com/oinkvm/oink, https://github.com/htrefil/rkvm, https://github.com/windoze/esparrier
- 라이선스: https://www.gnu.org/licenses/license-list.html#apache2, https://www.apache.org/licenses/GPL-compatibility.html, https://www.gnu.org/licenses/gpl-faq.html#v2v3Compatibility
