# 빌드와 테스트 <!-- Build and test -->

## Rust 앱 <!-- Rust app -->

Git으로 `main` 브랜치를 체크아웃하세요. rustup으로 `rust-toolchain.toml`의 도구 모음을 사용하세요.
워크스페이스 검사를 위해 cargo-nextest와 cargo-deny를 설치하세요. Ubuntu CI에서는 GPUI에 필요한
`libxkbcommon-x11-dev`, `libwayland-dev`, `libx11-xcb-dev`와 `libfontconfig-dev`도 설치합니다.

```sh
git clone --branch main https://github.com/bunny-holes/burrow.git
cd burrow
cargo build --locked -p burrow
cargo run --locked -p burrow
```

두 컴퓨터에서 `git rev-parse HEAD`를 실행해 같은 커밋을 사용하는지 확인하세요.

디버그 빌드와 릴리스 빌드는 이 컴퓨터의 신원 키와 배치판, 권한을 함께 씁니다.
어느 빌드든 [기록](diagnostics.md)을 더 자세히 보려면 실행할 때 `BURROW_LOG`를 지정하세요.

예시 데이터로 UI를 살펴보려면 디버그 빌드의 라이브러리를 사용하세요. 코어를 띄우지 않아 신원 키를 건드리지 않습니다.

```sh
cargo run --locked -p burrow -- --library
```

macOS에서 시스템 알림을 받으려면 디버그 번들을 빌드하고 여세요.

```sh
scripts/bundle-macos.sh
open target/debug/Burrow.app
```

스크립트는 기본으로 임시 서명을 합니다. 다시 빌드해도 권한을 유지하려면 `BURROW_SIGN_IDENTITY`에 로컬 코드 서명 ID를 지정하세요.
스크립트는 `--release` 옵션도 받습니다.

## 검사 <!-- Checks -->

```sh
scripts/check.sh
cargo nextest run --workspace --locked --run-ignored only --test-threads 1
reuse lint
```

스크립트는 서식, Clippy, 워크스페이스 테스트와 cargo-deny를 실행합니다.
두 번째 명령은 운영체제나 네트워크가 필요한 테스트를 실행합니다. 클립보드 테스트가 시스템 클립보드를 덮어쓸 수 있으므로 시험 환경을 사용하세요.
하나씩 실행하면 서로 간섭하지 않습니다. 변경에 필요한 검사는 [AGENTS.md](../../AGENTS.md)를 보세요.

## 홈페이지와 초안 <!-- Homepage and draft -->

Node.js, pnpm, 공개 저장소 읽기 권한으로 인증한 GitHub CLI(`gh`)와 로컬 서버용 Python 3을 준비하세요.
저장소 루트에서 실행하세요.

```sh
scripts/site.sh
python3 -m http.server --bind 127.0.0.1 --directory target/site 8000
```

8000번 포트의 로컬 서버를 여세요. 스크립트는 `gh release list`로 가장 최근에 게시한 `v2.0.0-next.N` 사전 릴리스를 찾습니다.
미리 보기가 있으면 `gh release view`로 파일을 읽어 다운로드 페이지에 표시합니다. 없으면 소스에서 빌드하는 법을 안내합니다.
결과는 사이트 밖의 `target/releases.json`에 저장합니다. 메타데이터가 없거나 태그가 다르거나 알 수 없는 파일이 있으면 빌드를 멈춥니다.

사이트 검사 전에 양쪽 잠금 파일대로 설치합니다. `site/src/lib/draft.ts`가 `design/src/lib`에서 Svelte 컴포넌트를 직접 불러오므로
정적 페이지와 대화형 초안은 항상 같은 커밋을 사용합니다. Vite가 Svelte 중복을 제거해 책상 컨텍스트를 공유합니다.
Tailwind는 그 컴포넌트를 읽습니다. 빌드할 때 크기를 잴 브라우저가 없으므로 표지와 배치판에 뷰박스를 지정합니다.
정적 화면마다 별도의 초안 책상이 있고 컨트롤은 조작할 수 없습니다.

사이트는 워크스페이스 버전, 초안의 표지와 노트, [컨셉](../../design/CONCEPT.ko.md), 계획, UI 안내와 사선 색 표를 읽습니다.
SvelteKit이 홈페이지, 컨셉, 다운로드, 모든 `docs/*.md`와 변경 기록을 클라이언트 스크립트 없이 미리 그립니다.
`/draft/`의 한국어 초안만 자바스크립트를 실행합니다. 스크립트는 빌드된 페이지, 예시와 링크를 검사한 뒤 `target/site`에 모읍니다.

[Paraglide JS](https://paraglidejs.com/sveltekit) 3.5.1(MIT)이 `site/messages/en.json`과 `ko.json`을 컴파일합니다.
주소만으로 기본 영어와 `/ko/`의 한국어를 구분합니다. 각 페이지의 언어 링크를 따라 다른 언어 페이지도 미리 그립니다.
두 파일의 키는 같아야 합니다. 영어 원본과 함께 `docs/ko/`와 `design/CONCEPT.ko.md`를 갱신하세요.
번역한 제목마다 마크다운 주석으로 원래 제목을 적어 빌드할 때 순서를 확인합니다. 변경 기록은 양쪽 모두 영어로 유지합니다.

웹사이트를 배포할 때는 `scripts/site.sh deploy`가 같은 검사를 실행하고 `vpx`로 Wrangler를 호출해 정적 파일을
[burrow.xiyo.dev](https://burrow.xiyo.dev)에 게시합니다. 인자가 없으면 로컬 빌드만 합니다.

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
