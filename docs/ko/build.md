# 빌드와 테스트 <!-- Build and test -->

개발 작업은 모두 `cargo xtask` 뒤에 낱말 하나를 붙여 실행합니다. `cargo xtask`만 치면 각 낱말이 받는 옵션을 알려 줍니다.
앞의 넷은 우리 저장소 어디서나 같고 [jeopseon-tasks](https://github.com/bunny-holes/jeopseon)에서 옵니다. 나머지의 절차는
`crates/xtask`에 Rust로 있습니다.

| 명령 | 하는 일 |
| --- | --- |
| `cargo xtask check` | 코드와 테스트를 Clippy로 검사합니다 |
| `cargo xtask test` | 테스트를 실행합니다 |
| `cargo xtask verify` | rustfmt, cargo-deny, Clippy와 테스트를 실행합니다. 커밋 전에 하는 검사입니다 |
| `cargo xtask clean` | cargo가 빌드한 것을 모두 지웁니다. 다 만든 앱, 홈페이지, 그림은 남습니다 |
| `cargo xtask dev` | 이 빌드의 Burrow를 이 컴퓨터에서 엽니다 |
| `cargo xtask desktop` | 이 컴퓨터용 Burrow를 빌드합니다. `--install`을 붙이면 설치합니다 |
| `cargo xtask mac` | `Burrow.app`을 빌드합니다. `--install`을 붙이면 이 Mac과 다른 Mac에 설치합니다 |
| `cargo xtask dist` | 현재 운영체제에 맞는 배포 파일을 만듭니다 |
| `cargo xtask site` | 홈페이지와 이 안내서를 검사하고 빌드합니다 |
| `cargo xtask compare` | 앱의 그림을 초안의 그림 옆에 놓습니다 |

설치와 게시는 요청할 때만 합니다. 결과물은 다 만들어진 뒤에만 이전 것을 대신합니다.

빌드한 것은 다음 명령을 위해 `target`에 남습니다. 5GB쯤입니다. 명령이 끝날 때마다 어느 명령도 더 쓰지 않는 것을 지우므로
폴더가 계속 커지지 않고, 직접 지울 필요도 없습니다. cargo 명령을 직접 실행하면 고른 크레이트가 달라 의존 크레이트를 다른
기능으로 한 번 더 빌드합니다.

## Rust 앱 <!-- Rust app -->

Git으로 `main` 브랜치를 체크아웃하세요. rustup으로 `rust-toolchain.toml`의 도구 모음을 사용하세요.
워크스페이스 검사를 위해 cargo-nextest와 cargo-deny를 설치하세요. Ubuntu CI에서는 GPUI에 필요한
`libxkbcommon-x11-dev`, `libwayland-dev`, `libx11-xcb-dev`와 `libfontconfig-dev`도 설치합니다.
CI는 Linux와 Windows에서 검사를 돌리지만 Burrow는 아직 Linux를 지원하지 않습니다.

```sh
git clone --branch main https://github.com/bunny-holes/burrow.git
cd burrow
cargo xtask dev
```

팀의 Developer ID가 없는 Mac에서는 Burrow를 열어 화면만 볼 수 있습니다. macOS가 마우스와 키보드를 쓸 권한을 유지해 주지 않기 때문입니다.
Developer ID가 있으면 아래처럼 먼저 설치합니다. Windows에서는 같은 빌드의 [서비스](install.md)도 설치하세요.
두 컴퓨터에서 `git rev-parse HEAD`를 실행해 같은 커밋을 사용하는지 확인하세요.

디버그 빌드와 릴리스 빌드는 이 컴퓨터의 신원 키와 배치판, 권한을 함께 씁니다.
어느 빌드든 [기록](diagnostics.md)을 더 자세히 보려면 실행할 때 `BURROW_LOG`를 지정하세요.

예시 데이터로 UI를 살펴보려면 디버그 빌드의 라이브러리를 사용하세요. 코어를 띄우지 않아 신원 키를 건드리지 않습니다.

```sh
cargo xtask dev --library
```

## Mac에서 빌드 써 보기 <!-- Try a build on a Mac -->

macOS는 손쉬운 사용과 입력 모니터링 권한을 요청한 앱에 줍니다. Burrow가 빌드를 바꿔도 권한을 유지하려면
팀의 Developer ID로 서명한 `/Applications/Burrow.app` 하나여야 합니다. 실제 Mac에서는 모든 빌드를 이 명령으로
써 보세요. `burrow` 실행 파일이나 다른 사본에는 권한을 주지 마세요.

```sh
cargo xtask dev                                   # 이 Mac
cargo xtask mac --install studio laptop           # 이 Mac과 ssh로 각 호스트
cargo xtask mac --install --dry-run studio        # 빌드하고 서명한 뒤 할 일만 출력
```

두 명령 모두 Burrow.app을 빌드하고 서명합니다(릴리스 빌드는 `--release`). 그리고 Mac마다 다음을 합니다.

- Burrow를 종료합니다. Burrow는 먼저 마우스와 키보드를 놓습니다.
- Spotlight가 찾은 Burrow 번들 ID의 다른 사본을 모두 `~/BurrowBackup/`에 zip으로 남기고 지워 하나만 남깁니다.
  `target` 폴더 아래의 빌드는 그대로 두고 Launch Services에서만 지웁니다.
- 번들을 `/Applications/Burrow.app`으로 설치하고 서명을 확인한 뒤 등록합니다.
- `open`으로 엽니다. 그래서 macOS는 터미널이나 ssh가 아니라 Burrow의 이름으로 권한을 요청합니다.
- 켜진 권한을 알려 줍니다. 예: `Studio: Input Monitoring: off — allow Burrow in System
  Settings › Privacy & Security › Input Monitoring`.

`--reset-permissions`는 먼저 Burrow의 두 권한을 지워 처음부터 시작합니다. 호스트는 `ssh`가 암호 없이
로그인하는 이름이어야 하고, 그 Mac에 사용자가 로그인해 있어야 합니다. `BURROW_LOG`를 지정하면 연 앱에 전해집니다.
Burrow는 [기록](diagnostics.md)을 `~/Library/Logs/Burrow/burrow.log`에 씁니다.

서명 신원은 `BURROW_SIGN_IDENTITY`나 키체인에 하나 있는 팀 `FN2KZ2J47B`의 Developer ID Application입니다.
없으면 아무것도 설치하지 않습니다. `cargo xtask mac`만 실행하면 서명한 앱을 `target/Burrow.app`에 두고 경로를 출력합니다.
Developer ID가 없으면 임시로 서명하므로 macOS가 빌드할 때마다 권한을 다시 묻습니다.

## 자동 업데이트 서명 <!-- Signing automatic updates -->

macOS 배포용 번들에만 `Contents/Resources/Burrow.version`에 미리 보기 번호까지 적습니다.
Windows x64에서는 Program Files에 설치한 프로그램만 스스로 업데이트할 수 있습니다.
릴리스 워크플로는 저장소 변수 `BURROW_UPDATE_PUBLIC_KEY`(Ed25519 공개 키 32바이트를 소문자 16진수로 표기)를
넣어 빌드합니다. 내장 공개 키가 없으면 업데이트를 조회하지 않습니다.

게시 작업은 이 공개 키와 짝인 Actions 비밀 값 `BURROW_UPDATE_PRIVATE_KEY`(PEM 형식의 Ed25519 비공개 키)를 씁니다.
ZIP과 EXE 이름 및 마지막 줄바꿈을 포함한 `sums.txt`의 SHA-256 두 줄에 서명하고 서명을 주석으로 덧붙입니다.
앱은 서명과 파일 해시를 검증한 뒤에만 파일을 씁니다. macOS에서는 번들 식별자와 코드 서명, 전체 버전을 검사합니다.
Windows에서는 EXE의 버전을 확인하고 터미널용 사본을 준비한 뒤 두 프로그램을 교체합니다.
게시 작업은 각 운영체제에서 `cargo xtask dist`로 만든 Windows x64용 EXE와 Apple silicon용 ZIP을 함께 받습니다.
서명 키를 저장소나 빌드 작업에 넣지 마세요. 키를 바꾸려면 이전 키로 서명한 전환용 릴리스를 배포하거나 새 앱을 직접 설치해야 합니다.

## 검사 <!-- Checks -->

```sh
cargo xtask verify                     # rustfmt, cargo-deny, Clippy와 워크스페이스 테스트
cargo xtask verify --all               # 운영체제나 네트워크가 필요한 테스트까지
cargo xtask check -p burrow-net        # 크레이트 하나를 Clippy로
cargo xtask test -p burrow-net         # 크레이트 하나의 테스트
cargo xtask test -- a_part_of_a_name   # 이름에 이 글자가 든 테스트
reuse lint
```

클립보드 테스트가 시스템 클립보드를 덮어쓸 수 있으므로 `--all`은 시험 환경에서 사용하세요. 컴퓨터의 클립보드, 포인터, 네트워크를
함께 쓰는 테스트는 하나씩 실행합니다(`.config/nextest.toml`). 변경에 필요한 검사는 [AGENTS.md](../../AGENTS.md)를 보세요.

## 홈페이지와 초안 <!-- Homepage and draft -->

Node.js, pnpm, 공개 저장소 읽기 권한으로 인증한 GitHub CLI(`gh`)와 로컬 서버용 Python 3을 준비하세요.
저장소 루트에서 실행하세요.

```sh
cargo xtask site
python3 -m http.server --bind 127.0.0.1 --directory target/site 8000
```

8000번 포트의 로컬 서버를 여세요. 명령은 `gh release list`로 최신 2.x 정식판을 찾습니다. 정식판이 없을 때만 번호가 붙은 미리 보기를 선택합니다.
`gh release view`로 파일을 읽어 사이트 밖의 `target/releases.json`에 결과를 저장합니다.
정식판에는 Apple Silicon용 ZIP과 Windows x64용 EXE, `sums.txt`가 모두 있어야 합니다.
정보가 빠졌거나 모르는 파일이 있으면 빌드를 중단합니다.

사이트 검사 전에 양쪽 잠금 파일대로 설치합니다. `site/src/lib/draft.ts`가 `design/src/lib`에서 Svelte 컴포넌트를 직접 불러오므로
정적 페이지와 대화형 초안은 항상 같은 커밋을 사용합니다. Vite가 Svelte 중복을 제거해 책상 컨텍스트를 공유합니다.
Tailwind는 그 컴포넌트를 읽습니다. 빌드할 때 크기를 잴 브라우저가 없으므로 표지와 배치판에 뷰박스를 지정합니다.
정적 화면마다 별도의 초안 책상이 있고 컨트롤은 조작할 수 없습니다.

사이트는 워크스페이스 버전, 초안의 표지와 노트, [컨셉](../../design/CONCEPT.ko.md), 계획, UI 안내와 사선 색 표를 읽습니다.
SvelteKit이 홈페이지, 컨셉, 다운로드, 모든 `docs/*.md`와 변경 기록을 클라이언트 스크립트 없이 미리 그립니다.
`/draft/`의 한국어 초안만 자바스크립트를 실행합니다. 명령은 빌드된 페이지, 예시와 링크를 검사한 뒤 `target/site`에 모읍니다.

[Paraglide JS](https://paraglidejs.com/sveltekit) 3.5.1(MIT)이 `site/messages/en.json`과 `ko.json`을 컴파일합니다.
주소만으로 기본 영어와 `/ko/`의 한국어를 구분합니다. 각 페이지의 언어 링크를 따라 다른 언어 페이지도 미리 그립니다.
두 파일의 키는 같아야 합니다. 영어 원본과 함께 `docs/ko/`와 `design/CONCEPT.ko.md`를 갱신하세요.
번역한 제목마다 마크다운 주석으로 원래 제목을 적어 빌드할 때 순서를 확인합니다. 변경 기록은 양쪽 모두 영어로 유지합니다.

웹사이트를 배포할 때는 `cargo xtask site --deploy`가 같은 검사를 실행하고 `vpx`로 Wrangler를 호출해 정적 파일을
[burrow.xiyo.dev](https://burrow.xiyo.dev)에 게시합니다. `--deploy`가 없으면 로컬 빌드만 합니다.

[Marked](https://github.com/markedjs/marked) 18.4.1은 유지보수 중인 MIT 라이선스의 파서입니다.
GitHub 형식 표와 빌드 시 저장소 링크를 변환하고 원시 HTML을 이스케이프하는 훅을 지원합니다.

설치 후 짧은 주기로 수정할 때는 다음을 실행하세요. 초안의 브라우저 테스트는 설치된 Google Chrome을 헤드리스 모드로 사용합니다.

```sh
pnpm --dir site check
pnpm --dir site build
pnpm --dir design check
pnpm --dir design build
pnpm --dir design test
```
