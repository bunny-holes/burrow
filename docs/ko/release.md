# 릴리스 <!-- Releases -->

## Burrow 2.0 미리 보기 <!-- Burrow 2.0 previews -->

Burrow는 `main`에서 개발합니다. 미리 보기는 `v2.0.0-next.N` 태그를 붙여 GitHub 사전 릴리스로 게시합니다.
미리 보기를 내기 전에도 워크스페이스 버전으로 소스 빌드를 식별할 수 있습니다.
통신 규약 번호가 다른 개발 빌드끼리는 연결할 수 없습니다. 호환성이 깨지면 [변경 기록](../../CHANGELOG.md)의 이전 안내를 따르세요.

## 첫 미리 보기를 내기 전에 <!-- Before the first preview -->

실제 Mac 두 대에서 근처 찾기, 연결, 입력과 클립보드 공유를 검증하세요.
양쪽에 같은 커밋을 사용하세요. 짝 맺기와 거절, 공유하는 변을 통한 왕복, 키를 길게 누르고 떼기, 텍스트 복사를 시험하세요.
공유를 멈춰 조종권이 돌아오는지 확인하세요. 창이 활성일 때와 뒤에 있을 때 모두 알림을 확인하세요.

[인수인계 문서](../../HANDOFF.md)에 남은 검증과 CI 작업이 있습니다. 태그 전에 CI 통과를 확인하는 등 릴리스 검사는 [AGENTS.md](../../AGENTS.md)를 따르세요.
[계획](../../design/PLAN.md)에 미리 보기 순서가 있습니다.

## 미리 보기 파일 만들기 <!-- Make the preview files -->

태그를 붙이기 전에 워크스페이스와 잠금 파일의 버전을 확인하세요. 그런 다음 릴리스 풀 리퀘스트의 브랜치에서
Apple silicon용 ZIP을 한 번 만들어 보세요.

```sh
gh workflow run preview.yml -R bunny-holes/burrow --ref BRANCH
```

`.github/workflows/preview.yml`은 ZIP을 `preview-arm64` 아티팩트로 남기고 아무것도 게시하지 않습니다.
풀 리퀘스트에서 저절로 돌지는 않습니다. `cargo xtask bundle --release --ad-hoc`으로 임시 서명만 합니다. Developer ID 서명과 Apple 공증은 없습니다.
처음 여는 방법은 [설치 안내](install.md)에 있습니다. Windows에서는 [소스에서 빌드하세요](build.md).
Linux는 아직 지원하지 않으므로 파일도 없습니다.

검사를 마치고 검토한 `main` 커밋에 `v2.0.0-next.N` 태그를 푸시하면 같은 작업이 실행됩니다.
태그가 패키지 버전과 일치하고 커밋이 `main`에 포함돼야 합니다. 빌드가 통과하면 게시 작업만
쓰기 권한을 받습니다. ZIP의 SHA-256 값을 `sums.txt`에 기록하고 저장소 내장 토큰으로
`gh release create --verify-tag --prerelease --latest=false`를 한 번 실행해 두 파일을 첨부합니다.
사전 릴리스에 Latest 표시가 없는지 확인하고 웹사이트를 다시 빌드하세요.

GitHub가 15분 동안 macOS 러너를 배정하지 못하면 `macos` 작업을 취소하고, 아무것도 게시되지 않습니다.
태그는 그대로 두고 같은 실행에서 그 작업과 게시 작업만 다시 실행하세요.

```sh
gh run list -R bunny-holes/burrow --workflow preview.yml --branch v2.0.0-next.1
gh run rerun RUN_ID -R bunny-holes/burrow --failed
```

다시 실행해도 같은 커밋과 태그를 사용합니다.
