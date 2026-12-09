# Burrow 2.0 아키텍처

`AGENTS.md`의 규칙이 왜 그런지, 무엇을 조사해서 정했는지 적는다. 화면은 `design/`의 Svelte 시안이 명세이고 `design/gpui/`가 GPUI로 된다는 증거다. 엔진이 할 일은 `PLAN.md`에 있다. 조사일: 2026-12-09.

## 1. 순서

1. **새 UI (Rust + GPUI)** 가 지금의 C++ 코어(`burrow-core`)를 어댑터로 부린다. 첫 미리보기 `v2.0.0-next.1`은 여기서 나온다.
2. **Rust 코어**가 같은 포트 뒤에서 C++ 코어를 갈아낀다. UI와 도메인은 한 줄도 안 바뀐다.

## 2. 구조: 헥사고날 + 순수한 중심

```
            ┌──────────── burrow (bin): 조립만 한다 ────────────┐
            │                                                   │
  burrow-ui (GPUI) ──메시지──▶ burrow-app ◀──이벤트── 어댑터들 (legacy core, mdns, store, notifier)
     ▲   주도 어댑터            update(state, msg) → effects        피주도 어댑터
     └──── 상태 스냅숏 ────────   포트 트레이트                      │
                                      │                              │
                                 burrow-domain (순수)                 └─ burrow-testkit: 모든 포트의 가짜 + 계약 테스트
```

- **도메인 (burrow-domain)**: 배치판, 선반, 컴퓨터, 레이아웃 rev, 조종, 알림 규칙. I/O, 시계, 난수, 비동기 런타임, GPUI 없음. 시각과 id는 인자로 받는다.
- **애플리케이션 (burrow-app)**: `State`, `Msg`, `update(&mut State, Msg) -> Vec<Effect>`. 결정은 전부 여기서, 순수 함수로. `Effect`는 "코어에 레이아웃 적용", "OS 알림" 같은 할 일 목록이고, 실행기가 포트를 불러 처리한 결과를 다시 `Msg`로 넣는다. 포트 트레이트도 여기 있다.
- **어댑터**: 번역만 한다. 결정이 들어가면 그건 앱 계층으로 옮긴다.
- **UI (burrow-ui)**: 상태를 그리고 메시지를 보낸다. 도메인을 직접 바꾸지 않는다.
- **조립 (burrow)**: 어떤 어댑터를 쓸지 고르고 잇는다. 로직 없음.

의존은 안쪽으로만: domain ← app ← adapters, ui ← bin. Cargo 의존성으로 강제된다(의존하지 않은 크레이트는 import할 수 없다).

### 포트 (UI 단계)

| 포트        | 하는 일                                               | 지금 어댑터                       | 나중 어댑터             |
| ----------- | ----------------------------------------------------- | --------------------------------- | ----------------------- |
| `Core`      | 시작·정지, 설정·레이아웃 적용, 지문·신뢰, 이벤트 흐름 | legacy: C++ `burrow-core`         | ipc: Rust 코어 프로세스 |
| `Discovery` | 근처 컴퓨터 찾기·알리기                               | mdns-sd (지금은 Qt GUI가 하던 일) | 같음                    |
| `Store`     | UI 쪽 설정·창 상태 저장                               | toml_edit + etcetera              | 같음                    |
| `Notifier`  | 창이 뒤에 있을 때 OS 알림                             | GPUI `show_system_notification`   | 같음                    |
| `Clock`     | 지금 시각, 타이머                                     | 시스템 시계                       | 같음                    |

UI와 코어는 **다른 프로세스**다. 코어는 UI 없이 돌아야 하고(트레이, 로그인 전), OS 권한(macOS 손쉬운 사용, Windows 서비스)이 바이너리 단위로 붙고, 라이선스(§7)도 그걸 요구한다. Rust 코어도 별도 바이너리로 내고 안에서 다시 헥사고날로 짠다(InputCapture, InputEmulation, Transport, Clipboard 포트).

### Core 포트의 최소 계약 (C++ 코어 조사 결과)

```rust
pub trait Core {
    fn start(&mut self, role: Role) -> Result<(), CoreError>;     // 설정 파일 쓰기, burrow-core <role> 띄우기 | Windows는 daemon에 configFile + start
    fn stop(&mut self) -> Result<(), CoreError>;                  // IPC "stop", bye/종료 기다림, 1초 뒤 강제 종료
    fn apply(&mut self, cfg: &CoreConfig) -> Result<(), CoreError>; // 설정 키 + burrow-server.conf, 돌고 있으면 재시작
    fn local_fingerprint(&mut self) -> Result<Fingerprint, CoreError>;
    fn trust(&mut self, fp: Fingerprint, peer: PeerRole) -> Result<(), CoreError>;
    fn events(&self) -> EventStream<CoreEvent>;  // 실행기 중립 (채널)
}
```

C++ 코어와 Qt GUI 사이에서 실제로 오가는 것 (`src/` 기준):

- **설정**: Qt INI 설정 파일(`lib/common/Settings.h:37-149`, 모드는 정수)과 `burrow-server.conf`(`gui/config/ServerConfig.cpp:158-184`). 코어는 시작할 때 한 번 읽는다. 설정을 바꾸면 GUI가 코어를 재시작한다.
- **IPC**: 로컬 소켓 `burrow-core`, UTF-8 한 줄에 `cmd=arg` 하나(`deskflow/ipc/IpcServer.cpp`). GUI→코어는 `stop`, `noop`뿐. 코어→GUI는 `connectionState`, `connectedClients`, `secureSocket`, `peerFingerprint`, `unrecognisedClient`, `connectionRefused`, `retryIn`, `missingKeyboardLayouts`, `bye`.
- **TLS**: 인증서 `tls/burrow.pem`은 GUI가 만든다. 신뢰 목록 `tls/trusted-servers`·`trusted-clients`에 `v2:sha256:<hex>` 한 줄씩.
- **mDNS**: GUI에만 있다(`gui/discovery/DiscoveryController.cpp`). 새 UI가 직접 해야 한다.
- **로그**: 화면에 보여 주기만 한다. 상태를 로그에서 읽지 않는다(지금 GUI도 안 한다).
- **취약한 점**: IPC 핸드셰이크가 `버전+gitSha` 정확히 일치를 요구한다. 줄 끝 없는 읽기는 버려진다(한 번에 한 줄씩 써야 한다). 조회 명령이 없어 늦게 붙으면 스냅숏을 못 받는다.
- **지금은 못 보는 것**: 누가 커서를 가졌는지(로그 한 줄뿐, `server/Server.cpp:473`), 클립보드가 어디서 왔는지(`Server.cpp:1507`). → `PLAN.md` §8의 C++ 변경 네 가지로 푼다.

대칭 피어(`PLAN.md` §0)는 C++ 코어가 아직 서버/클라이언트라서, legacy 어댑터가 역할을 정해 숨긴다. 도메인과 UI는 처음부터 대칭으로 짠다.

## 3. 테스트: 싼 곳에 몰아서

| 층               | 무엇을                                                         | 도구                                                                 | 비중                                                         |
| ---------------- | -------------------------------------------------------------- | -------------------------------------------------------------------- | ------------------------------------------------------------ |
| domain, app      | 규칙, `update`, 효과 목록                                      | `#[test]`, proptest, testkit 가짜                                    | 대부분. 밀리초, GPUI·I/O 없음                                |
| 포트 계약        | 같은 테스트 묶음을 가짜와 실제 어댑터에 모두 돌림              | testkit 계약 묶음                                                    | 포트마다 하나. 실제 어댑터는 `#[ignore]`로, CI에서 한 OS     |
| 와이어·파일 형식 | IPC 줄, INI, TOML, 이후 Rust 코어 프로토콜                     | insta 스냅숏                                                         | 형식마다 몇 개                                               |
| UI               | 클릭 → 메시지, 상태 → 글자·접근성 이름, **아무것도 안 움직임** | `#[gpui::test]`, `TestAppContext`, `VisualTestContext::debug_bounds` | 화면마다 몇 개. Svelte 쪽 "nothing moves" 테스트를 옮겨 온다 |
| 픽셀             | 주요 화면 몇 장                                                | `HeadlessAppContext::capture_screenshot` + 우리 비교                 | 아주 적게, 일부러 갱신                                       |
| 끝에서 끝        | 실제 두 대                                                     | 수동                                                                 | 미리보기 태그 전에만                                         |

- 하지 않는다: 우리 코드를 mockall로 흉내(가짜가 더 단순하면 가짜), GPUI 자체 테스트, `sleep` (가짜 `Clock`과 GPUI의 결정적 스케줄러를 쓴다).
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
  - 포인터 숨기기 없음(타이핑 중 숨기기만) → 코어가 OS 수준에서 숨긴다.
  - 트레이 없음 → `tray-icon` (Linux는 `ksni`도).
  - 뒤에 있는 창은 애니메이션 프레임을 안 그린다.
  - `AnchoredPopup`은 Wayland 전용.
  - 프로토타입은 `gpui_platform`에 `wayland`, `x11` 기능이 빠져 Linux 백엔드가 없었다 → 고쳤다.
- **대안 비교** (요약): iced(MIT, 접근성 없음, 연 1회), Slint(GPL-3/상용, AccessKit), egui(MIT/Apache, 즉시 모드, kittest), Floem(정체), Makepad(드묾), Dioxus Native(알파), Xilem(Apache-2.0, 연 1회). 그림 자유도·다중 창·테스트·접근성을 다 갖춘 건 GPUI뿐이다.
- **결정**: Zed git rev를 전체 SHA로 고정하고 `Cargo.lock`을 커밋한다. 2–4주마다 따로 올린다. gpui-kit은 공식 crates.io 배포가 시작되고 gpui-kit이 그걸 따를 때 다시 본다.

## 5. 라이브러리 (UI 단계와 코어 단계)

| 용도            | 고른 것                                                                    | 이유                                                        | 피할 것                                            |
| --------------- | -------------------------------------------------------------------------- | ----------------------------------------------------------- | -------------------------------------------------- |
| 근처 찾기       | mdns-sd 0.22                                                               | 순수 Rust, Avahi·Bonjour 없이 3 OS, 런타임 중립, Apache/MIT | zeroconf(시스템 데몬 필요)                         |
| 설정 저장       | serde + toml_edit 0.25 + etcetera 0.11                                     | 주석 보존, OS 경로                                          | directories(보관됨)                                |
| UI↔코어 IPC     | interprocess 2.4 + tokio-util LengthDelimitedCodec + serde_json, 버전 봉투 | 3 OS 로컬 소켓, 디버깅 쉬움                                 | bincode(RUSTSEC-2025-0141, 관리 중단)              |
| 로그            | tracing, tracing-subscriber, tracing-appender                              | 표준                                                        |                                                    |
| 트레이          | tray-icon (+ ksni)                                                         | GPUI에 없음                                                 |                                                    |
| OS 알림         | GPUI `show_system_notification`                                            | 3 OS 내장                                                   |                                                    |
| 클립보드 (코어) | arboard 3.7 (+`wayland-data-control`)                                      | 가장 널리 씀                                                |                                                    |
| 전송 (코어)     | tokio + quinn 0.11 (`rustls-aws-lc-rs`) + rcgen, 지문 고정                 | X25519MLKEM768 기본, 포인터는 데이터그램                    | quinn 기본값(ring, 양자 내성 없음)                 |
| 입력 (코어)     | objc2-core-graphics, windows 0.101, ashpd + reis, x11rb, evdev             | 관리됨, 관대한 라이선스                                     | rdev(3년 무배포), rdevin(버려짐), enigo는 시제품만 |
| 테스트          | cargo-nextest, proptest, insta, cargo-llvm-cov, cargo-mutants              |                                                             |                                                    |
| 품질            | cargo-deny(라이선스 허용 목록), cargo-shear, clippy                        | Zed·uv 설정 참고                                            |                                                    |

**릴리스 프로필**: Zed처럼 `lto = "thin"`, `codegen-units = 1`, `debug = "limited"`로 시작한다. 할당기는 시스템 것부터, 재 보고 바꾼다. 입력 경로는 OS와 네트워크가 지연을 정하므로 PGO는 나중이다. 핫 패스(이벤트 인코딩, 포인터)는 할당 없이 짜고 criterion으로 잰다.

**참고할 Rust KVM 프로젝트**: lan-mouse(GPL-3.0-or-later, 5.6k★, UDP+DTLS, 입력 크레이트 분리), oink(GPL-3.0-only, quinn+rustls, SPAKE2 페어링), rkvm·mykvm·zerog·HomeKVM(MIT), esparrier(MIT, 지금 Deskflow 와이어 프로토콜의 Rust 구현). MIT는 고지를 남기고 가져다 쓸 수 있다. GPL-3 코드는 §7이 정해지기 전에는 생각만 빌린다.

## 6. 비동기

GPUI는 자기 실행기를 쓴다. tokio가 필요한 어댑터(IPC, 나중의 전송)는 자기 스레드에서 런타임을 돌리고 채널로 앱과 이어진다. 포트 시그니처에 tokio 타입을 넣지 않는다. mdns-sd는 자기 스레드와 flume 채널로 돌아서 그대로 맞는다.

## 7. 라이선스 (결정 필요)

- Burrow는 지금 **GPL-2.0-only + OpenSSL 예외**다. GPUI의 모든 `gpui*` 크레이트는 **Apache-2.0**이고, Rust TLS 쪽 ring과 aws-lc도 Apache-2.0을 포함한다. FSF와 Apache 재단 모두 Apache-2.0은 GPLv2와 함께 쓸 수 없고 GPLv3와는 된다고 본다(gnu.org/licenses/license-list.html#apache2, apache.org/licenses/GPL-compatibility.html).
- 그래서 지금 정한 것: 새 Rust UI와 C++ 코어는 한 바이너리로 링크하지 않는다(별도 프로세스, IPC). 새 Rust 코드는 Deskflow C++을 옮겨 쓰지 않고 `design/`과 `PLAN.md`로부터 새로 짠다.
- 남은 결정: 새 Rust 크레이트의 라이선스. 추천은 **GPL-3.0-or-later**: 카피레프트를 유지하고, GPUI·rustls·aws-lc와 맞고, lan-mouse·oink 코드도 쓸 수 있다. 출시 전에 법률 검토를 받는다.
- `design/gpui` 프로토타입은 지금 `REUSE.toml`에서 GPL-2.0-only로 표시돼 있어 GPUI와 맞지 않는다. 위 결정과 함께 고친다(배포하는 바이너리는 아니다).

## 출처

- GPUI: https://github.com/zed-industries/zed (main `c6e642c`, 2026-12-09), https://crates.io/crates/gpui, https://github.com/zed-industries/zed/discussions/55271, https://github.com/zed-industries/gpui, https://github.com/longbridge/gpui-kit, https://crates.io/crates/gpui-pre, https://github.com/zed-industries/awesome-gpui
- Rust 크레이트: crates.io API와 각 GitHub 저장소(버전·날짜는 2026-12-09 기준), https://rustsec.org/advisories/RUSTSEC-2025-0141, https://github.com/rustls/rustls/releases
- KVM 프로젝트: https://github.com/feschber/lan-mouse, https://github.com/oinkvm/oink, https://github.com/htrefil/rkvm, https://github.com/windoze/esparrier
- 라이선스: https://www.gnu.org/licenses/license-list.html#apache2, https://www.apache.org/licenses/GPL-compatibility.html, https://www.gnu.org/licenses/gpl-faq.html#v2v3Compatibility
