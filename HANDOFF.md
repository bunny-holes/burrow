# Burrow HANDOFF — 2026-12-09

다음 세션은 이 파일부터 읽는다. 규칙은 `AGENTS.md`(모든 작업)와 `design/UI.md`(`burrow-ui` 작업), 할 일은 `design/PLAN.md`, 이유는 `design/ARCHITECTURE.md`에 있다. 이 파일은 작업이 어디까지 왔는지만 적는다.

## 목표와 결정

- Burrow 2.0은 Deskflow와 갈라선 새 Rust 앱이다. GPL-3.0-or-later, 프로세스 하나, `next` 브랜치에서 만든다.
- 네 원칙을 따른다: 클린 아키텍처, 헥사고날, FSD 2.1, 클린 코드. 원칙마다 맡는 곳과 검사가 `AGENTS.md` 첫 표에 있다.
- 규칙은 둘로 나눴다. `AGENTS.md`는 매 세션 읽는 것(고리, 코어 루프, 포트, 클린 코드, 검사)만, `design/UI.md`는 UI 작업 때 읽는 것(레이어, 역할, 배치 사다리, 상태 거주지, UI 테스트)이다.
- 적대적 검토로 덜어 낸 것: 기한 있는 예외 파일과 그 규칙(위반을 남겨야 할 때 사람이 정하고 그때 만든다), `@x`·작은 슬라이스의 기계 검사, 크레이트마다 바깥 의존 허용 목록(domain·app만 남김), `missing_docs` 계열 린트, 공유 View마다 테스트 네 개.
- 넣은 것: 코어 루프의 모양(`update` 서명, 효과 버퍼 재사용, `Changed`일 때만 `Presenter`), 패닉과 종료, 네트워크 신뢰 경계와 mDNS 정리, ALPN 버전, 입력 안전(눌린 키 떼기, 탈출 키), 저장(설정과 신원 분리, 원자적 쓰기), OS 권한, 로그.
- 저장소는 포크 관계를 끊었다(2026-12-09, GitHub API에서 `fork: false`). 1.x 릴리스, `v1.*` 태그, `main`은 그대로다.
- 알림은 셋뿐이다: 근처에서 찾음, 연결됨, 끊김. 창이 활성이면 창 안, 아니면 OS 알림(내용만). 커서가 넘어가는 것은 알리지 않는다.

## 끝난 것

- 이번 커밋: 적대적 검토를 반영했다. UI 규칙을 `design/UI.md`로 옮기고, 위의 덜어 낸 것·넣은 것을 적용하고, GPUI·도구에 대한 틀린 사실을 고쳤다(`ARCHITECTURE.md` §2–§5, `PLAN.md` §0–§5).
- `b93ced89` `burrow-ui`의 역할, 배치 사다리, 상태 거주지, 이 파일.
- `ec5b2c93` `AGENTS.md`를 네 원칙으로 정리했다.
- `983cd226` Deskflow 코드, CMake·Qt 빌드, 옛 CI와 라이선스를 지웠다. LICENSE·REUSE.toml을 GPL-3.0-or-later로 새로 썼다.
- `a5fc8c7b` `7d9d66fc` `65e48b5e` `62075026` 설계, 계획, 브랜치·미리보기 태그 규칙.
- 화면 시안: Svelte 테스트 71개 통과(`design/`). GPUI 시제품(zed `9c4be02`)은 macOS에서 빌드·확인했다.

## 진행 중

- 없음. Rust 코드는 아직 한 줄도 없다.

## 다음: 1단계, 근처 찾기 (순서대로)

1. 워크스페이스: 루트 `Cargo.toml`에 `members = ["crates/*"]`, `exclude = ["design/gpui"]`, `[workspace.dependencies]`(zed 핀), `[workspace.lints]`(`AGENTS.md`의 목록, pedantic은 `priority = -1`), 릴리스 프로필(`panic = "abort"`). 크레이트마다 `[lints] workspace = true`. zed 핀의 `rust-toolchain.toml`과 같은 채널. domain·app의 `clippy.toml`, SPDX 목록을 담은 `deny.toml`, `scripts/check.sh`, macOS·Windows·Linux CI. 크레이트는 1단계에 필요한 여섯만: `burrow-domain`, `burrow-app`, `burrow-testkit`, `burrow-discovery`, `burrow-ui`, `burrow`.
2. 아키텍처 테스트, 매니페스트 규칙만(`cargo metadata`): `CRATE_DEPENDENCY_FORBIDDEN`, `EXTERNAL_CRATE_UNLISTED`, `LINTS_NOT_INHERITED`. 규칙마다 깨는 픽스처 하나.
3. domain·app을 테스트 먼저, `update(&mut State, now, Msg, &mut Vec<Effect>) -> Changed`로: 근처에서 찾은 컴퓨터는 선반에 오고, 알림은 `PLAN.md` §5 규칙(창 활성 여부는 `Msg`)을 따른다. testkit을 쓰는 테스트는 `crates/<crate>/tests/`에.
4. mdns-sd로 `burrow-discovery`: `PLAN.md` §3의 서비스 이름·TXT·정리 규칙, 끌 때 내리기. `Discovery` 계약 묶음을 가짜와 진짜 모두 통과.
5. `burrow-ui`를 `design/UI.md`대로: `app`의 세그먼트와 `pages/desk`(선반을 스냅숏에서 그림), Library. `design/gpui`에서 옮기고 Svelte 시안과 맞춘다. 이때 UI 아키텍처 규칙 다섯을 더한다.
6. macOS 앱 신원: GPUI 앱 시작 전에 `set_app_identity`. `.app`으로 묶고 고정된 로컬 인증서로 서명하는 스크립트(서명이 바뀌면 권한을 다시 묻는다).
7. 실제 컴퓨터 두 대에서 `burrow`를 켜면 서로 선반에 보이고 알림이 뜨면 1단계 끝. macOS 로컬 네트워크 권한, Windows 방화벽 허용이 필요할 수 있다.

## 사람이 정할 것

- 앱 식별자(번들 ID)와 macOS 서명 인증서.
- 상대만 나를 배치판에 올렸을 때 이 컴퓨터에 무엇을 보여 줄지, 지문을 눈으로 맞춰 보게 할지(`PLAN.md` §1).
- 선반에 담는 수의 상한(제안: 64).
- "너무 커서 못 보냄"을 넷째 알림으로 둘지 토스트로 둘지(`PLAN.md` §5).
- OS 권한이 막혔을 때의 화면, Linux 트레이 아이콘.
- `--headless`일 때 알림을 어디로 보낼지.
- Svelte 시안(`design/`)도 FSD 구조로 옮길지. 지금은 명세라서 그대로 둔다.
- 1.x 기능 중 무엇을 2.0에 넣을지, Windows 로그인·UAC 서비스를 언제 넣을지(`PLAN.md` §6).
- 입력 지연 목표치.

## 하지 말 것 (해 봤다가 안 된 것)

- GPUI는 숨긴 창에 프레임을 주지 않고, 보이지만 활성이 아닌 창은 약 30fps로 줄인다. 처음부터 보여야 할 것을 애니메이션으로 띄우면 숨긴 창에서는 안 보인다(시제품 `--notice`에서 겪음).
- macOS `osascript display notification`은 종료 코드 0이어도 배너가 안 뜰 수 있다. GPUI `show_system_notification`은 앱 번들 밖에서 조용히 버려진다. OS 알림은 `set_app_identity`와 서명된 `.app`으로 확인한다.
- `명령 | tail`로 종료 코드를 가리지 않는다. 서식 오류가 커밋에 들어간 적이 있다.
- git 명령을 동시에 돌리지 않는다(`index.lock` 충돌).
- `reuse`는 PATH에 없다. `uvx --from 'reuse[charset-normalizer]' reuse lint`로 돌린다. gitignore된 폴더는 건너뛴다.
- 시안 밖에서 Playwright 스크립트를 돌릴 때는 `NODE_PATH=design/node_modules`.
- 시제품에 pedantic을 켜면 경고가 153개 나온다. 그래서 pedantic은 허용 목록과 함께 켠다. 목록을 넓히기 전에 코드를 고친다.
