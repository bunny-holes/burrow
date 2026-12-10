# Burrow 2.0 아키텍처

`AGENTS.md`의 규칙이 왜 그런지, 무엇을 조사해서 정했는지 적는다. 화면은 `design/`의 Svelte 시안이 명세이고 `design/gpui/`가 GPUI로 된다는 증거다. 앱이 할 일은 `PLAN.md`에 있다. 조사일: 2026-12-09.

## 1. 방향

- **네 가지 원칙.** 클린 아키텍처(크레이트를 고리로, 의존은 안쪽으로), 헥사고날(포트와 어댑터), Feature-Sliced Design 2.1(`burrow-ui` 안), 클린 코드(모듈 안). 원칙마다 맡는 곳과 깨지면 잡는 검사가 따로 있다(`AGENTS.md` 첫 표). 어느 쪽인지 애매하면 그 부분을 맡은 원칙이 정한다.
- **Deskflow와 갈라선 새 Rust 앱.** 1.x(Deskflow 포크)를 고쳐 쓰지 않는다. C++ 코어를 어댑터로 부리는 중간 단계도 두지 않는다. 버릴 코드를 만들지 않기 위해서다.
- **모듈러 모놀리스.** 실행 파일 하나, 프로세스 하나. 창·트레이·코어가 같이 돈다. 경계는 프로세스가 아니라 크레이트와 트레이트다. 그래서 IPC 프로토콜도, 권한을 두 번 받는 일도 없다. 나중에 더할 것은 Windows 로그인 화면·UAC용 작은 서비스 하나와, 창 없는 `--headless`(같은 바이너리)다.
- **GPL-3.0-or-later.** GPUI(Apache-2.0), rustls·aws-lc, lan-mouse 크레이트(GPL-3.0-or-later)를 모두 함께 쓸 수 있다(§7).
- **진짜로 도는 조각으로 키운다.** 1. 근처 찾기 → 2. 연결 → 3. 마우스·키보드 → 4. 클립보드. 조각마다 같은 앱이 실제로 동작한다. 4까지 되면 첫 미리보기.
- **화면은 시안대로 먼저 옮긴다**(2026-12-10). 화면까지 조각을 따라 옮기니 1단계의 앱은 제목 줄과 선반뿐이라 시안과 전혀 달라 보였고, 시안이 맞는지도 앱에서 볼 수 없었다. 그래서 시안의 창 전체를 기능보다 먼저 옮긴다. 아직 없는 사실은 빈 상태로, 아직 없는 동작의 컨트롤은 누를 수 없는 그림으로 둔다. 지어낸 데이터와 가짜 동작은 여전히 없어서, 화면이 보여 주는 것은 모두 참이다.

## 2. 구조: 클린 아키텍처 고리 + 헥사고날

```
burrow (bin): 조립, 시스템 시계
│
├─ burrow-ui (GPUI, 트레이) ──Msg──▶ burrow-app ◀──포트 이벤트── 어댑터들: burrow-net, -discovery, -input, -clipboard, -store
│        ▲                        update(state, now, msg, effects)
│        └── Presenter·Notifier ── 포트 트레이트
│                                     │
│                                burrow-domain (순수)
└─ burrow-testkit: 가짜 + 계약 테스트 + 아키텍처 테스트
```

- **도메인 (burrow-domain)**: 배치판, 선반, 컴퓨터, 레이아웃 rev, 조종권, 화면 가장자리 판정, 알림 규칙. I/O, 시계, 난수, 비동기 런타임, GPUI 없음. 시각과 id는 인자로 받는다.
- **애플리케이션 (burrow-app)**: `State`, `Msg`, `Effect`, `Snapshot`, `update(&mut State, now, Msg, &mut Vec<Effect>) -> Changed`. 결정은 전부 여기서, 순수 함수로. `Effect`는 "이 컴퓨터에 포인터 보내기", "OS 알림" 같은 할 일 목록이고, 코어 루프가 포트를 불러 처리한 결과를 다시 `Msg`로 넣는다. 포트 트레이트도 여기 있다.
- **어댑터**: 번역만 한다. 결정이 들어가면 앱 계층으로 옮긴다.
- **UI (burrow-ui)**: 스냅숏을 그리고 메시지를 보낸다. `Presenter`·`Notifier` 포트의 어댑터이기도 하다.
- **조립 (burrow)**: 어댑터를 고르고 잇는다. `Clock`의 실제 어댑터(std 시계와 타이머 스레드)도 여기 둔다. 결정은 없다.

의존은 안쪽으로만: domain ← app ← adapters, ui ← bin. Cargo가 강제하고, 아키텍처 테스트가 domain은 serde·thiserror만, app은 거기에 tracing만 쓰는지 본다. domain·app의 `clippy.toml`은 시계·파일·네트워크·환경 변수·sleep을 막는다(`disallowed-methods`, `disallowed-types`). 바깥 고리는 자기 메커니즘에 필요한 것을 쓰고 §5에 적는다.

### 포트

| 포트             | 하는 일                                               | 어댑터                                            | 가짜                                       |
| ---------------- | ----------------------------------------------------- | ------------------------------------------------- | ------------------------------------------ |
| `Discovery`      | 근처 컴퓨터 찾기·알리기                               | burrow-discovery (mdns-sd)                        | 목록을 손으로 넣는 가짜                    |
| `Transport`      | 연결, 핸드셰이크, 지문, 입력·배치판·클립보드 주고받기 | burrow-net (quinn + rustls)                       | 메모리 안 연결: 한 테스트에 컴퓨터 여러 대 |
| `InputCapture`   | 이 컴퓨터의 마우스·키보드 잡기, 가장자리에서 가두기   | burrow-input (lan-mouse `input-capture` + 보강)   | 이벤트를 주입하는 가짜                     |
| `InputEmulation` | 넘어온 입력을 이 컴퓨터에 넣기, 커서 숨기기           | burrow-input (lan-mouse `input-emulation` + 보강) | 받은 이벤트를 기록하는 가짜                |
| `Clipboard`      | 읽기·쓰기·바뀜 감지                                   | burrow-clipboard (arboard)                        | 메모리                                     |
| `Store`          | 설정·배치판·신원·믿은 지문 저장                       | burrow-store (toml_edit + etcetera)               | 메모리                                     |
| `Presenter`      | 바뀐 `Snapshot`을 화면에 넘기기                       | burrow-ui                                         | 마지막 것을 기록                           |
| `Notifier`       | 창이 활성이 아닐 때 OS 알림                           | burrow-ui (GPUI `show_system_notification`)       | 기록                                       |
| `Clock`          | 지금 시각, 타이머                                     | burrow (bin)                                      | 손으로 돌리는 시계                         |

- 결과를 내는 포트는 자기 이벤트 타입(`port::discovery::Event`)을 받는 싱크로 시작한다. 어댑터와 계약 묶음은 `Msg`를 모르고, `run`이 이벤트를 `Msg`로 바꾼다. 그래야 어댑터가 앱의 메시지 목록에 묶이지 않는다.
- 계약 묶음은 CI가 실제 어댑터를 돌릴 수 있는 포트에만 둔다. `Presenter`·`Notifier`·`Clock`은 미리보기 전에 손으로 확인한다. `Notifier`는 서명된 앱 번들 밖에서 아무것도 하지 않아 자동으로 확인할 수 없다(§4).

### 두 개의 루프

- **코어 루프** (`burrow_app::run`, 보통 스레드 하나): `Msg`마다 `Clock`을 한 번 읽어 `update`를 부르고, 모인 `Effect`를 포트에 넘긴다. 효과 버퍼를 다시 쓰므로 포인터 이벤트마다 할당하지 않는다. `now`는 도메인의 `Timestamp`(단조 시계의 지속 시간)라서 테스트가 시각을 정한다.
- 포트는 바로 돌아온다. 비동기 일은 어댑터 안에서 한다. bin이 tokio 런타임 하나를 만들어 `Handle`을 필요한 어댑터에 넘긴다(burrow-net, 그리고 lan-mouse 입력 크레이트도 tokio를 쓴다). 그래서 domain·app에 비동기 런타임이 없고, 포트에도 tokio 타입이 없다.
- **UI 루프** (GPUI): `update`가 `Changed`를 돌려줄 때만 `Presenter`로 `Snapshot`이 간다. 포인터 움직임만으로는 바뀌지 않는다. burrow-ui는 `Presenter`·`Notifier`를 기다릴 수 있는 채널 하나에 넣기만 하고, GPUI 앞쪽 작업 하나가 그것을 비우며 마지막 `Snapshot`을 쥔다. GPUI `ForegroundExecutor`는 `Send`가 아니라 코어 스레드가 직접 부를 수 없고, 폴링 타이머는 늦고 헛돈다(시제품 트레이는 100ms 폴링이었다).
- UI만 아는 사실 중 코어가 판단에 쓰는 것(창이 활성인가)은 `Msg`로 보내 `State`에 둔다. 알림을 창 안에 낼지 OS로 낼지는 도메인 규칙이다.
- 패닉은 프로세스를 끝낸다(패닉 훅이 기록, 릴리스는 `panic = "abort"`). 코어 스레드만 죽고 창이 멈춘 스냅숏을 그리는 상태, 3단계부터는 입력이 잡힌 채 커서가 숨은 상태를 만들지 않기 위해서다. 끝내기는 `Msg`다: 루프가 모든 포트를 멈추고(mDNS 내리기, 입력 놓기) bin이 기다린 뒤 GPUI가 끝난다.
- 핫 패스(잡기 → 가장자리 판정 → 보내기 → 넣기)는 할당 없이 짜고 criterion으로 잰다. 코어 스레드를 한 번 건너는 비용이 재어서 문제가 되면 그때 핫 패스만 따로 뺀다.
- mdns-sd는 자기 스레드와 flume 채널로 돌아서 그대로 맞는다. 입력 잡기는 OS마다 자기 스레드가 필요하다(macOS 이벤트 탭 런루프, Windows 저수준 훅의 메시지 루프: 1초 안에 돌려주지 않으면 Windows가 훅을 조용히 뗀다).
- 가장자리를 넘는 순간은 OS·컴포지터가 안다(Wayland는 포털의 장벽만 준다). 도메인은 배치판에서 "이 컴퓨터의 어느 변에 누가 있는가"만 정하고, `InputCapture`는 그 변을 지키다가 넘으면 알린다. 이것은 결정이 아니라 장치다. lan-mouse `input-capture`는 `Send`가 아니라서 자기 스레드의 current-thread 런타임에서 돈다(3단계 전에 다시 확인).

### UI 안: Feature-Sliced Design 2.1

규칙은 `design/UI.md`에 있고, UI를 만질 때만 읽는다. 코어는 포트로 바깥과 만나지만 UI는 화면 단위로 자라서, `burrow-ui`의 모듈은 FSD 2.1로 나눈다. 아래는 그 규칙과 검사의 이유다.

### 규칙과 검사: 왜 이렇게 하나

- **View와 Screen을 나누는 이유는 기계적 경계다.** View(GPUI `RenderOnce`)는 값과 콜백만으로 그려지니 코어 없이 Library와 테스트에서 돈다. Screen(GPUI `Render` 엔티티)은 스냅숏과 `Msg`에 묶여 그렇게 못 돈다. 그래서 Screen에는 로직을 두지 않고, 판단은 `burrow-app`으로, 화면용 변환은 순수 함수(`api`의 표현 변환)로 민다. "업계 관용(container/presentational)이라서"가 근거가 아니다. 그 관용은 원저자가 거둬들였다.
- **State·Actions 묶음은 Screen이 묶는 View에만.** `shared` 부품은 Zed의 `Button`처럼 자기 필드를 빌더로 받는다. 모든 부품에 묶음을 만들면 시제품을 옮기는 일이 다시 설계하는 일이 된다.
- **표현 변환을 순수 함수로** 두면 화면 로직 테스트가 GPUI 없이 밀리초에 끝난다.
- **배치 사다리**(페이지에서 태어나고, 둘째 사용처가 생길 때만 내려가고, 하나로 줄면 돌아간다)는 FSD 2.1의 "페이지 먼저"와 Steiger의 `insignificant-slice`를 옮긴 것이다. 미리 나누면 경계 판정에 시간을 쓰고 틀린 경계가 굳는다. 돌아가는 것은 실패 규칙이 아니라 "다음에 그 코드를 만질 때"다. 사용처 하나를 지운 커밋이 관계없는 이동까지 떠안지 않게 하려는 것이다.
- **상태 자리**는 "이 상태의 정본이 어디인가"를 위에서부터 묻는다. 다른 컴퓨터와 나누거나 재시작 뒤에도 남는 상태가 UI에 있으면 창 없는 실행에서 사라진다. 창이 활성인지 같은 사실도 판단에 쓰이면 코어로 간다.
- **바깥 크레이트 허용 목록은 안쪽 두 고리에만.** 런타임·OS·GPUI가 domain·app으로 새는 것만이 구조 문제다. 바깥 고리는 메커니즘이 사는 곳이라, 목록을 두면 금방 틀리고(시제품 chrome의 objc2처럼) 막기만 한다.
- **네트워크는 신뢰 경계다.** KVM은 받은 입력을 이 컴퓨터에 넣는다. 믿지 않은 지문에서 온 입력이 들어가면 그대로 원격 조종이 된다. mDNS로 온 이름도 OS 알림 제목이 되므로 주장으로 다룬다.
- **위반은 끄지 않고 고친다.** 예외 파일은 꼭 남겨야 할 위반이 처음 생길 때 만든다(그때 `{rule, path, reason, until}`). 위반 0에서 시작하므로 미리 만들면 쓸 일 없는 장치와 날짜로 깨지는 CI만 생긴다. 린트는 `#[allow]` 대신 `#[expect(…, reason)]`로 끈다. 더는 걸리지 않으면 경고하므로 죽은 억제가 남지 않는다. 일부 타깃·OS에서만 걸리면 `cfg_attr`로 좁힌다. 안 그러면 다른 OS의 CI가 깨진다.
- **아키텍처 테스트는 코드와 함께 자란다.** 판정할 것이 없는 규칙을 먼저 만들면 도구가 프로젝트가 된다. 컴파일러가 이미 막는 것(조각 안으로 파고들기)은 규칙으로 두지 않고 그 전제(세그먼트가 비공개인가)만 본다. UI에서 다른 조각을 전체 경로로만 부르게 하면 규칙이 접두사 비교로 끝나고, 이름 해석기를 짤 필요가 없다.
- **pedantic과 허용 목록.** 시제품에 돌려 보니 경고 153개 중 대부분이 숫자 캐스트, 16진 색, 긴 render 함수였다. GPUI 코드의 본성이라 처음부터 허용 목록에 둔다.
- **`unwrap` 금지, `expect` 허용.** `expect("…")`의 글이 곧 "왜 실패하지 않는가"의 기록이라, 따로 주석 규칙을 둘 필요가 없다.
- **역할 검토**: 정적 검사는 자리와 이름만 본다. 결정이 맞는 층에 있는지는 읽어야 안다. 그래서 커밋 전에 diff를 한 번 더 읽는다.

## 3. 테스트: 싼 곳에 몰아서

할 일은 `AGENTS.md`(코어)와 `design/UI.md`(화면)에 있다. 여기는 이유다.

- 대부분의 테스트는 domain·app에 둔다. 순수 함수라 밀리초에 돌고, 시각은 `now` 인자, 다른 컴퓨터는 메모리 `Transport`라서 대칭 피어·조종권·끊김을 한 프로세스에서 본다.
- testkit 가짜를 쓰는 테스트는 `crates/<크레이트>/tests/`에 둔다. testkit이 app에 의존하므로, app 안의 단위 테스트가 testkit을 쓰면 크레이트가 두 번 컴파일되어 트레이트가 맞지 않는다. `update`는 순수 함수라 가짜가 필요 없다.
- 포트 계약 묶음은 가짜와 실제 어댑터가 같은 약속을 지키는지 본다. 가짜만 맞고 실제가 다르면 그 위의 테스트가 모두 거짓이 된다.
- 와이어·설정 형식은 insta 스냅숏으로 본다. 바뀌면 일부러 바꾼 것인지 확인한다.
- UI는 클릭 → `Msg`, 상태 → 글자·접근성 이름, "아무것도 안 움직임"만 본다. Screen에 로직이 없으니 그 이상은 표현 변환과 app 테스트가 덮는다.
- 픽셀은 macOS에서 몇 장만 본다. Windows에는 헤드리스 렌더러가 없다(`current_headless_renderer`가 `None`). Zed 안에도 `HeadlessAppContext` 스크린샷을 쓰는 테스트가 없어 검증되지 않은 길이다.
- GPUI 테스트 API는 git main에 있다: `crates/gpui/src/app/test_context.rs`, `headless_app_context.rs`, `examples/testing.rs`. `debug_bounds`는 gpui의 `test-support` 기능과 디버그 빌드에서만 값이 있다. 기본 테스트 플랫폼은 글자를 재지 않으므로(`NoopTextSystem`), 글자 폭에 기대는 테스트는 `build_with_text_system`으로 실제 글자 시스템을 쓴다.
- 하지 않는다: 우리 코드를 mockall로 흉내 내기(가짜가 더 단순하면 가짜), GPUI 자체 테스트, `sleep`.
- 도구: cargo-nextest, proptest, insta(2단계부터), cargo-llvm-cov, cargo-mutants(가끔, domain에), criterion(입력 핫 패스, 3단계).

## 4. GPUI 조사

- **독립 저장소와 crates.io**: 2026-12-09에 GPUI가 zed 저장소에서 나와 zed-industries/gpui로 옮겨졌고, crates.io에 0.3.0이 올라왔다(태그 `v0.3.0` = `531fd5d`, Apache-2.0). `gpui`, 플랫폼을 고르는 `gpui_platform`, 시스템마다의 `gpui_platform_macos`·`_linux`·`_windows`·`_ios`·`_web`, Apple 공통의 `gpui_platform_apple`(Metal, CoreText), 렌더러 `gpui_renderer_wgpu`·`_d3d11`, 그리고 git 포크였던 것들의 판(`zed-font-kit`, `zed-xim`, `zed-scap`)이다. 그 전의 crates.io `gpui`는 0.2.2(2025-10-22)에 멈춰 있었다.
- **main에 들어온 것**: 플랫폼 분리(`gpui_platform`, #49277), AccessKit 접근성(#56065), OS 알림 `show_system_notification`(#61189), 헤드리스 창·스크린샷 테스트(#45259, #64969, #66344), Linux cosmic-text, Windows D3D11 분리.
- **우리 핀**: `=0.3.0`(2026-12-10). 그 전에는 zed 커밋 `9c4be02`에 git으로 묶었고, 옮길 때 고칠 코드는 없었다(`gpui_apple`이 `gpui_platform_apple`로 이름만 바뀜). 툴체인은 zed-industries/gpui의 그 판에 있는 `rust-toolchain.toml`(1.100.0)을 따른다. `design/gpui` 시제품은 예전 zed 커밋에 남는다.
- **핀 올리기**: 새 판마다 따로 커밋한다. zed-industries/gpui의 그 사이 변경(`git log vOLD..vNEW`, 릴리스 노트)을 읽고, 그 판의 `rust-toolchain.toml`에 맞추고, 세 OS에서 빌드·테스트하고, `node scripts/ui-compare.mjs`로 그림이 그대로인지 본다.
- **다른 프로젝트들**: 대부분 커뮤니티 주간 스냅숏 `gpui-pre`(0.3.16 = zed@344bcda)를 쓴다. longbridge/gpui-component는 **gpui-kit**으로 이름이 바뀌었고(22k★, Apache-2.0, 컴포넌트 75개+), 2026-12-10의 `gpui-component` 0.13.0도 아직 `gpui-pre` `=0.3.16`에 정확히 묶여 있다. 우리 `gpui`와 섞으면 서로 다른 `gpui` 타입 두 개가 들어온다.
- **빈 곳과 우회**:
  - `gpui_platform`은 `font-kit`, `wayland`, `x11` 기능이 있어야 한다. 없으면 macOS는 글자를 못 그리고 Linux는 백엔드가 없다.
  - macOS가 늘 Titled 창을 만든다 → objc2로 style mask를 고친다(`design/gpui/src/chrome.rs`).
  - style mask를 바꾸면 AppKit이 새 틀 뷰를 만들고 창 자신을 first responder로 둔다. 키 누름은 key equivalent로만 GPUI에 닿고 뗌은 사라져 키보드 클릭(Enter·Space)이 안 된다 → 바꾼 뒤 GPUI 뷰에 `makeFirstResponder:`.
  - `open_window` 안에서 style mask를 바꾸면 AppKit이 그 자리에서 크기 바뀜을 보내고, App을 빌리고 있던 GPUI가 "RefCell already borrowed"를 남긴다. 그 크기 바뀜 하나만 버려진다.
  - 글자 간격 없음 → `burrow-ui`의 `shared::text`가 글리프를 하나씩 밀어 그리는 엘리먼트(`SpacedLine`)를 둔다. 고정폭 글꼴이라 시안과 정확히 같다. 비례 글꼴이나 여러 줄에는 아직 쓰지 않는다.
  - div 변형 없음 → 필요하면 직접 엘리먼트.
  - div에 접근성의 비활성(disabled)이 없다 → `burrow-ui`의 `shared::a11y::Disabled`가 감싼 요소의 accesskit 노드에 직접 적는다. GPUI의 접근성 JSON 덤프(`debug_a11y_tree_json`)에는 disabled가 나오지 않고 테스트 플랫폼은 받은 트리를 버리니, 테스트는 요소가 쓰는 노드를 직접 읽는다.
  - macOS에서 GPUI는 CoreGraphics의 글꼴 다듬기를 따라 글자 색이 밝을수록 획을 굵게 그린다(`gpui_platform_apple`의 `glyph_dilation_for_color`, 사용자의 다듬기 설정을 따름, 밖에서 바꿀 수 없음). 헤드리스 Chrome으로 찍은 시안보다 글자가 조금 굵고 어두운 테마에서 더하다. 맥 앱의 보통 모습이라 그대로 둔다.
  - div의 점선 테두리(`border_dashed()`)는 무늬를 고를 수 없다: 선 굵기의 두 배를 긋고 한 배를 비우며, 변마다 점선으로 시작하고 끝나게 늘린다(`shaders.metal`). Chrome의 1px `dashed`는 더 길게 긋는다(시안 그림에서 약 3.4px 긋고 1.6px 비움). 그래서 앱의 선반 테두리와 칸 사이 점선이 조금 촘촘하다. 맞춰야 하는 곳은 canvas 경로에 `dash_array`를 준다(선반 카드의 점선 테두리, `draw::edged_plate`).
  - 포인터 숨기기 없음(타이핑 중 숨기기만) → `burrow-input`이 OS 수준에서 숨긴다.
  - 트레이 없음 → tray-icon. Linux는 tray-icon의 `ksni` 기능(기본 기능 끔): 기본 AppIndicator 백엔드는 GPUI가 돌리지 않는 GTK 루프가 필요하다. macOS에서는 메인 스레드에서 만든다.
  - 플랫폼이 숨김으로 보고한 창(완전히 가려짐, 최소화, 다른 Space)은 프레임을 받지 않고, 보이지만 비활성인 창은 약 30fps로 묶인다(`inactive_frame_interval`). 처음부터 보여야 할 것을 애니메이션으로 띄우지 않는다.
  - 창이 가려졌는지는 macOS 밖에서 알 수 없다(Windows는 완전히 가려져도 Visible, X11과 구형 Wayland는 보고하지 않음). 그래서 알림 기준은 창이 활성인가(`is_window_active`)다.
  - OS 알림은 macOS에서 앱 번들 밖이면 조용히 버려진다. macOS GPUI는 `set_app_identity`를 무시하고 번들의 identifier를 읽는다. bin은 창을 열기 전에 `set_app_identity`를 부른다(Windows AUMID, Linux 앱 이름).
  - `ForegroundExecutor`는 `Send`가 아니다. 코어 스레드는 채널로만 UI에 닿는다.
  - `AnchoredPopup`은 Wayland 전용.
  - `WindowKind::Floating`은 macOS에서 NSPanel이고, 패널은 다른 앱이 앞에 오면 숨는다(`hidesOnDeactivate`, GPUI가 바꾸지 않음) → 디버그 창은 `chrome::floating`이 틀을 뗄 때 `setHidesOnDeactivate: NO`도 보낸다.
  - 창 그림자는 시안의 CSS 그림자(데스크 창 `0 18px 26px rgb(0 0 0 / .14)`, 디버그 창 `0 12px 24px rgb(0 0 0 / .18)`)가 아니라 macOS 시스템 그림자다. 투명 창에서 그린 모양을 따르지만 퍼짐과 짙기가 조금 다르다.
  - 테스트 플랫폼의 `start_window_move`는 구현되지 않아 패닉한다. 끌기는 손으로 본다.
  - GPUI는 시스템의 동작 줄이기 설정을 읽지 않는다. macOS 플랫폼이 `App::set_reduce_motion`을 부르지 않아 `reduce_motion`은 앱이 넣어야 켜진다. 또 `reduce_motion`이면 반복 애니메이션(`Animation::repeat`)을 시작 모습(delta 0)으로 멈춰 그린다. 시안의 멈춘 모습이 시작 모습과 다르면(새 고리의 sweep) `with_animation`을 빼고 멈춘 모습을 직접 그린다. OS 설정은 `app::motion`이 macOS(`NSWorkspace`)와 Windows(`SPI_GETCLIENTAREAANIMATION`)에서 창을 열 때와 창이 활성이 될 때 읽어 넣는다. Linux는 아직 읽지 않는다.
- **대안 비교** (요약): iced(MIT, 접근성 없음, 연 1회), Slint(GPL-3/상용, AccessKit), egui(MIT/Apache, 즉시 모드, kittest), Floem(정체), Makepad(드묾), Dioxus Native(알파), Xilem(Apache-2.0, 연 1회). 그림 자유도·다중 창·테스트·접근성을 다 갖춘 건 GPUI뿐이다.
- **결정**: crates.io의 `gpui`를 `=x.y.z`로 정확히 고정하고 `Cargo.lock`을 커밋한다. `gpui-pre`·gpui-kit을 옆에 두지 않는다.

## 5. 라이브러리

| 용도        | 고른 것 (2026-12-09)                                                                                                                                                                                                                                                                                      | 이유                                                                                                                                                                                                                                                                                        | 피할 것                                            |
| ----------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------- |
| UI          | GPUI (crates.io `=0.3.0`, `burrow-ui`는 기본 기능 끔, 2026-12-10) + async-channel 2. bin은 `gpui_platform`(`font-kit`·`wayland`·`x11`, 기본 기능 끔, 2026-12-10). `burrow-ui`의 macOS 그림 테스트는 `gpui_platform_apple`(같은 판, `font-kit`, Apache-2.0, 2026-12-10)과 `gpui_platform`의 `test-support` | §4. async-channel은 GPUI가 이미 쓴다. `gpui_platform`은 macOS 글자 시스템을 메인 스레드에서 만드는 플랫폼을 거쳐서만 주어서, 테스트 스레드에서 그리려면 `gpui_platform_apple`의 CoreText를 직접 쓴다                                                                                        | gpui-pre·gpui-kit과 섞기                           |
| 창 틀       | objc2 0.6.5 + raw-window-handle 0.6.2 (`burrow-ui`, macOS만, 2026-12-10)                                                                                                                                                                                                                                  | GPUI는 macOS 창에 늘 제목 있는 틀을 준다. AppKit 창의 style mask를 바꾸고 키를 GPUI 뷰에 돌려주는 `unsafe` 한 곳                                                                                                                                                                            | cocoa·objc 0.2(옛 바인딩)                          |
| 동작 줄이기 | windows 0.62.2 (`burrow-ui`, Windows만, `Win32_UI_WindowsAndMessaging`, MIT OR Apache-2.0, 2026-12-10). macOS는 창 틀의 objc2                                                                                                                                                                             | GPUI가 OS의 동작 줄이기 설정을 읽지 않는다. GPUI가 이미 같은 판을 빌드해서 새로 빌드되는 크레이트가 없다                                                                                                                                                                                    | GPUI와 다른 판                                     |
| 트레이      | tray-icon 0.28 (Linux: `ksni` 기능, 기본 기능 끔)                                                                                                                                                                                                                                                         | GPUI에 없음. macOS는 메인 스레드                                                                                                                                                                                                                                                            | 기본 AppIndicator 백엔드(GTK 루프 필요)            |
| OS 알림     | GPUI `show_system_notification` + `set_app_identity`                                                                                                                                                                                                                                                      | 3 OS 내장. macOS는 앱 번들 필요                                                                                                                                                                                                                                                             |                                                    |
| 전송        | rustls 0.23.48 (`aws_lc_rs`, `std`) + aws-lc-rs 1.19 + rustls-webpki 0.103.17 (SPKI 꺼내기) + rcgen 0.14.12 (`aws_lc_rs`), 지문 고정 (`burrow-net`, 2026-12-10). tokio 1.54 + quinn 0.11 (`rustls-aws-lc-rs`)은 2b에서                                                                                    | X25519MLKEM768 기본, TLS 1.3만. 포인터는 QUIC 데이터그램, 키·버튼·넘김은 신뢰 스트림, 클립보드는 따로 스트림. aws-lc-sys의 라이선스는 ISC·Apache-2.0·MIT·BSD-3-Clause(OR 안의 MIT-0)라 허용 목록 안이다. rustls의 `aws_lc_rs` 기능이 `prebuilt-nasm`을 켜서 Windows 빌드에 NASM이 필요 없다 | quinn 기본값(ring, 양자 내성 없음)                 |
| 근처 찾기   | mdns-sd 0.22.1 (`default-features = false`, `logging`. 2026-12-09)                                                                                                                                                                                                                                        | 순수 Rust, Avahi·Bonjour 없이 3 OS. 자기 스레드로 돌아 런타임이 필요 없다                                                                                                                                                                                                                   | zeroconf(시스템 데몬 필요), `async` 기능           |
| 입력        | lan-mouse `input-capture`·`input-emulation` 0.4 (안에서 tokio를 쓴다) + objc2-core-graphics, windows 0.101, ashpd + reis, x11rb, evdev                                                                                                                                                                    | Wayland(GNOME·KDE·wlroots)까지 되는 부분은 가져오고, 빈 곳(X11 잡기, Windows 로그인 화면)은 직접                                                                                                                                                                                            | rdev(3년 무배포), rdevin(버려짐), enigo는 시제품만 |
| 클립보드    | arboard 3.7 (+`wayland-data-control`)                                                                                                                                                                                                                                                                     | 가장 널리 씀                                                                                                                                                                                                                                                                                |                                                    |
| 저장        | serde + toml_edit 0.25 + etcetera 0.11                                                                                                                                                                                                                                                                    | 주석 보존, OS 경로                                                                                                                                                                                                                                                                          | directories(etcetera로 충분)                       |
| 직렬화      | 와이어는 postcard 1.2(`default-features = false`, `use-std`) + ALPN 버전, 설정은 TOML                                                                                                                                                                                                                     | 작고 빠름. 기본 기능이 끌어오는 heapless 0.7은 피한다(2단계에 cargo deny로 확인)                                                                                                                                                                                                            | bincode(RUSTSEC-2025-0141)                         |
| 로그        | tracing, tracing-subscriber 0.3.23(`env-filter`, stderr, `BURROW_LOG`, bin, 2026-12-10), 파일 로그를 넣을 때 tracing-appender. GPUI·mdns-sd·lan-mouse의 `log`는 bin이 tracing으로 잇는다                                                                                                                  | 표준                                                                                                                                                                                                                                                                                        |                                                    |
| 이 컴퓨터   | getrandom 0.4.4 + gethostname 1.1.0 (bin, 2026-12-10)                                                                                                                                                                                                                                                     | 켤 때마다 새 id(OS 난수 16바이트), 이름은 호스트 이름                                                                                                                                                                                                                                       | rand(스레드 로컬 상태가 필요 없다)                 |
| 테스트      | cargo-nextest, proptest, insta, cargo-llvm-cov, cargo-mutants, criterion                                                                                                                                                                                                                                  |                                                                                                                                                                                                                                                                                             |                                                    |
| 품질        | cargo-deny(라이선스 허용 목록, `AGENTS.md`의 SPDX id), cargo-shear, clippy                                                                                                                                                                                                                                | Zed·uv 설정 참고                                                                                                                                                                                                                                                                            |                                                    |
| 글꼴 검사   | skrifa 0.44 (`burrow-ui` 개발 의존, 기본 기능 끄고 `std`, 2026-12-10)                                                                                                                                                                                                                                     | 묶은 글꼴에서 OS가 찾는 family(nameID 16, 없으면 1)와 굵기를 읽는다. GPUI가 usvg로 이미 들여온다                                                                                                                                                                                            | ttf-parser(RUSTSEC-2026-0192, 유지보수 끝남)       |
| 접근성      | accesskit 0.24 (`burrow-ui`, GPUI가 쓰는 판, MIT OR Apache-2.0, 2026-12-10). 테스트는 serde_json 1 (`burrow-ui` 개발 의존, MIT OR Apache-2.0, 2026-12-10)                                                                                                                                                 | GPUI div에 없는 접근성 속성(지금은 disabled)을 노드에 적으려면 `accesskit::Node`를 이름으로 불러야 하는데 gpui가 다시 내보내지 않는다. 테스트는 GPUI가 JSON으로 내놓는 트리를 읽는다. 둘 다 이미 lock에 있었다                                                                              | GPUI와 다른 판                                     |
| 구조 검사   | cargo_metadata 0.23 + toml 1 (testkit 개발 의존, 2026-12-09)                                                                                                                                                                                                                                              | cargo가 읽은 매니페스트를 그대로 받는다. `[lints]`는 metadata에 없어 toml로 읽는다                                                                                                                                                                                                          | 매니페스트를 손으로 파싱하기                       |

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

- GPUI: https://github.com/zed-industries/zed (main `c6e642c`, 2026-12-09), https://crates.io/crates/gpui (0.3.0, 2026-12-09), https://github.com/zed-industries/zed/discussions/55271, https://github.com/zed-industries/gpui, https://github.com/longbridge/gpui-kit, https://crates.io/crates/gpui-pre, https://github.com/zed-industries/awesome-gpui
- Rust 크레이트: crates.io API와 각 GitHub 저장소(버전·날짜는 2026-12-09 기준), https://rustsec.org/advisories/RUSTSEC-2025-0141, https://github.com/rustls/rustls/releases
- Feature-Sliced Design 2.1: https://feature-sliced.design/docs/reference/layers, https://feature-sliced.design/docs/reference/public-api, https://feature-sliced.design/docs/guides/migration/from-v2-0, https://github.com/feature-sliced/documentation/releases/tag/v2.1, https://github.com/feature-sliced/steiger
- GPUI 사실 확인(핀 `9c4be02`): `crates/gpui/src/platform.rs`(창 보임·프레임), `crates/gpui_macos/src/system_notifications.rs`(앱 번들), `crates/gpui_platform/src/gpui_platform.rs`(헤드리스 렌더러), `crates/gpui/src/elements/div.rs`(`debug_selector`), `crates/gpui/src/executor.rs`(`ForegroundExecutor`). 0.3.0으로 옮길 때 다시 확인: `gpui_platform_apple`의 `AppleTextSystem`, `gpui_platform`의 `current_headless_renderer`, `gpui_platform_apple`의 `glyph_dilation_for_color`
- KVM 프로젝트: https://github.com/feschber/lan-mouse (이슈 #105, #459, PR #544, #555), https://github.com/oinkvm/oink, https://github.com/htrefil/rkvm, https://github.com/windoze/esparrier
- 라이선스: https://www.gnu.org/licenses/license-list.html#apache2, https://www.apache.org/licenses/GPL-compatibility.html, https://www.gnu.org/licenses/gpl-faq.html#v2v3Compatibility
