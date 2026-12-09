# Burrow HANDOFF — 2026-12-09

다음 세션은 이 파일부터 읽는다. 규칙은 `AGENTS.md`, 할 일은 `design/PLAN.md`, 이유는 `design/ARCHITECTURE.md`에 있다. 이 파일은 작업이 어디까지 왔는지만 적는다.

## 목표와 결정

- Burrow 2.0은 Deskflow와 갈라선 새 Rust 앱이다. GPL-3.0-or-later, 프로세스 하나(모듈러 모놀리스), `next` 브랜치에서 만든다.
- 네 원칙을 따른다: 클린 아키텍처, 헥사고날, FSD 2.1, 클린 코드. 원칙마다 맡는 곳과 검사가 `AGENTS.md` 첫 표에 있다.
- UI 규칙은 소유자의 다른 프로젝트에서 써 온 아키텍처 규격(FSD 2.1 방언, 역할 이름, 배치 사다리, 기한 있는 예외, 역할 검토)에 맞췄다. Rust·GPUI로 옮긴 모양은 `AGENTS.md`의 FSD 절이다.
- 저장소는 포크 관계를 끊었다(2026-12-09, GitHub API에서 `fork: false`). 1.x 릴리스, `v1.*` 태그, `main`은 그대로다.
- 알림은 셋뿐이다: 근처에서 찾음, 연결됨, 끊김. 창이 앞에 있으면 창 안, 아니면 OS 알림(내용만). 커서가 넘어가는 것은 알리지 않는다.

## 끝난 것

- `ec5b2c93` `AGENTS.md`를 네 원칙으로 정리했다. 코어 루프는 `burrow-app` 안의 보통 스레드로 정했다.
- `983cd226` Deskflow 코드, CMake·Qt 빌드, 옛 CI와 라이선스를 지웠다. LICENSE·REUSE.toml을 GPL-3.0-or-later로 새로 썼다.
- `a5fc8c7b` `7d9d66fc` `65e48b5e` `62075026` 설계, 계획, 브랜치·미리보기 태그 규칙.
- 화면 시안: Svelte 테스트 71개 통과(`design/`). GPUI 시제품(zed `9c4be02`)은 macOS에서 빌드·확인했다.
- 이번 커밋: `AGENTS.md`에 역할(View·Screen·State·Actions·표현 변환), 배치 사다리, 상태 거주지, 바깥 크레이트 허용 목록, 네트워크 신뢰 경계, 기한 있는 예외, 역할 검토를 더했다. 이 파일을 만들었다.

## 진행 중

- 없음. Rust 코드는 아직 한 줄도 없다.

## 다음: 1단계, 근처 찾기 (순서대로)

1. 워크스페이스: 루트 `Cargo.toml`(`[workspace.dependencies]`, 린트, 릴리스 프로필), zed 핀 커밋의 `rust-toolchain.toml`과 같은 채널, `deny.toml`, `architecture.toml`(빈 예외 목록), macOS·Windows·Linux CI. 크레이트는 1단계에 필요한 여섯만: `burrow-domain`, `burrow-app`, `burrow-testkit`, `burrow-discovery`, `burrow-ui`, `burrow`.
2. 아키텍처 테스트를 기능 코드보다 먼저.
3. domain·app을 테스트 먼저, 가짜 `Discovery`·`Clock`으로: 근처에서 찾은 컴퓨터는 선반에 오고, 알림은 `PLAN.md` §5 규칙을 따른다.
4. mdns-sd로 `burrow-discovery`, `Discovery` 계약 묶음 통과.
5. `burrow-ui`: `app`과 `pages/desk`(선반을 스냅숏에서 그림)와 Library 페이지. `design/gpui`에서 옮기고 Svelte 시안과 맞춘다.
6. 실제 컴퓨터 두 대에서 `burrow`를 켜면 서로 선반에 보이고 알림이 뜨면 1단계 끝.

## 사람이 정할 것

- Svelte 시안(`design/`)도 FSD 구조로 옮길지. 지금은 명세라서 그대로 둔다.
- 1.x 기능 중 무엇을 2.0에 넣을지, Windows 로그인·UAC 서비스를 언제 넣을지(`PLAN.md` §6).

## 하지 말 것 (해 봤다가 안 된 것)

- GPUI는 뒤에 있는 창에 애니메이션 프레임을 주지 않는다. 처음부터 보여야 할 것을 애니메이션으로 띄우면 안 보인다(시제품 `--notice`에서 겪음).
- macOS `osascript display notification`은 종료 코드 0이어도 배너가 안 뜰 수 있다(권한·집중 모드). OS 알림은 GPUI `show_system_notification`과 서명된 앱 번들로 확인한다.
- `명령 | tail`로 종료 코드를 가리지 않는다. 서식 오류가 커밋에 들어간 적이 있다.
- git 명령을 동시에 돌리지 않는다(`index.lock` 충돌).
- `reuse lint`는 깨끗한 작업 트리에서 본다. 추적하지 않는 `design/node_modules`가 걸린다.
- 시안 밖에서 Playwright 스크립트를 돌릴 때는 `NODE_PATH=design/node_modules`.
