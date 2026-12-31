# 릴리스 <!-- Releases -->

## 정식판과 미리 보기 <!-- Stable releases and previews -->

Burrow는 풀 리퀘스트를 통해 `main`에서 개발합니다. 정식판 `2.0.0`에는 `v2.0.0` 태그를 붙여 GitHub 최신 릴리스로 게시합니다.
`v2.0.0-next.N` 형식의 미리 보기는 사전 릴리스로 게시하며 Latest 표시를 붙이지 않습니다.
업그레이드와 프로토콜 변경은 [변경 기록](../../CHANGELOG.md)에서 확인하세요.

## 태그를 붙이기 전에 <!-- Before tagging -->

워크스페이스와 잠금 파일의 버전, 릴리스 설명을 확인하세요. 두 컴퓨터에 같은 빌드를 설치해 근처 찾기,
짝 맺기와 거절, 공유하는 변을 통한 왕복, 누른 키 해제, 텍스트와 그림 복사, 공유 중지와 알림을 확인하세요.
업데이트 시 조종권이 돌아오고 다시 연결되는지, 자동 업데이트를 끄면 그 선택이 유지되는지도 확인하세요.

릴리스 브랜치에서 게시하지 않고 두 플랫폼의 파일을 만들어 보세요.

```sh
gh workflow run preview.yml -R bunny-holes/burrow --ref BRANCH
```

워크플로가 macOS와 Windows에서 `cargo xtask dist`를 실행합니다. 아티팩트는 `burrow-macos-arm64`와
`burrow-windows-x64`입니다. Mac 앱은 임시 서명만 하고 Apple 공증을 받지 않습니다.
Windows EXE에는 Authenticode 서명이 없습니다. 설치 방법은 [설치 안내](install.md)를 보세요.

## 게시와 확인 <!-- Publish and verify -->

CI가 통과하고 풀 리퀘스트가 병합되면 `main`에서 검토한 커밋에 태그를 붙이세요.
태그는 워크스페이스 버전과 일치해야 합니다. 게시 작업은 두 파일을 검사하고 자동 업데이트를 위해
[SHA-256 목록](build.md)에 서명합니다. ZIP과 EXE, `sums.txt`를 함께 게시합니다.
릴리스 유형, 해시, 서명과 파일을 확인한 뒤 [홈페이지](build.md)를 배포하세요.

실행 환경을 배정받지 못하면 태그를 그대로 두고 같은 커밋에서 실패한 작업만 다시 실행하세요.

```sh
gh run list -R bunny-holes/burrow --workflow preview.yml --branch v2.0.0
gh run rerun RUN_ID -R bunny-holes/burrow --failed
```
