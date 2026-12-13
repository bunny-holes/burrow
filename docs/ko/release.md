# 릴리스 <!-- Releases -->

## Burrow 2.0 미리 보기 <!-- Burrow 2.0 previews -->

Burrow는 `main`에서 개발합니다. 미리 보기는 `v2.0.0-next.N` 태그를 붙여 GitHub 사전 릴리스로 게시합니다.
미리 보기를 내기 전에도 워크스페이스 버전으로 소스 빌드를 식별할 수 있습니다.
통신 규약 번호가 다른 개발 빌드끼리는 연결할 수 없습니다. 호환성이 깨지면 [변경 기록](../../CHANGELOG.md)의 이전 안내를 따르세요.

## 첫 미리 보기를 내기 전에 <!-- Before the first preview -->

실제 컴퓨터 두 대에서 근처 찾기, 연결, 입력과 클립보드 공유를 검증하세요.
양쪽에 같은 커밋을 사용하세요. 짝 맺기와 거절, 공유하는 변을 통한 왕복, 키를 길게 누르고 떼기, 텍스트 복사를 시험하세요.
공유를 멈춰 조종권이 돌아오는지 확인하세요. 창이 활성일 때와 뒤에 있을 때 모두 알림을 확인하세요.

[인수인계 문서](../../HANDOFF.md)에 남은 검증과 CI 작업이 있습니다. 태그 전에 CI를 다시 켜는 등 릴리스 검사는 [AGENTS.md](../../AGENTS.md)를 따르세요.
[계획](../../design/PLAN.md)에 미리 보기 순서가 있습니다.

## 미리 보기 파일 만들기 <!-- Make the preview files -->

`main`의 검토를 마친 커밋을 사용하세요. 태그를 붙이기 전에 워크스페이스 버전과 잠금 파일을 내보낼 미리 보기에 맞추세요.
Apple silicon Mac에서 다음 명령으로 게시하지 않고 같은 파일을 만들 수 있습니다. 워크플로처럼 임시 서명합니다.

```sh
pkgid=$(cargo pkgid --locked -p burrow)
version=${pkgid##*[#@]}
bundle=$(cargo xtask bundle --release --ad-hoc)
cd target/release
archive="burrow-$version-macos-arm64.zip"
ditto -c -k --keepParent "$bundle" "$archive"
shasum -a 256 "$archive" > sums.txt
```

릴리스 검사가 끝나고 해당 `v2.0.0-next.N` 태그를 푸시하면 `.github/workflows/preview.yml`이 실행됩니다.
커밋이 `main`에 포함되고 패키지 버전이 일치하며 실행 환경이 arm64인지 확인합니다.
macOS에서 같은 ZIP과 체크섬을 만듭니다. 배포용 서명은 없습니다. `cargo xtask bundle --ad-hoc`은 임시 서명만 하며 Developer ID 서명이나 Apple 공증을 하지 않습니다.

워크플로는 저장소에 내장된 GitHub 토큰만 사용합니다. `gh release create --verify-tag --prerelease --latest=false`로 두 파일을 첨부합니다.
미리 보기가 사전 릴리스로 표시되고 Latest 표시가 없는지 확인한 뒤 웹사이트를 다시 빌드해 미리 보기를 반영하세요.
Windows와 Linux 미리 보기는 계속 [소스에서 빌드](build.md)합니다.
