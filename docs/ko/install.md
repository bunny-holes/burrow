# Burrow 설치 <!-- Install Burrow -->

## 소스에서 2.0 써 보기 <!-- Try 2.0 from source -->

예전 디버그 빌드에서 맺은 짝을 유지하려면 처음 실행하기 전에 [변경 기록](../../CHANGELOG.md)에 따라 파일을 옮기세요.

사용하는 플랫폼에 첫 미리 보기가 나오기 전까지는 두 컴퓨터에서 `main`의 [같은 커밋을 빌드하세요](build.md).
두 컴퓨터를 같은 네트워크에 연결하세요. rustup과 플랫폼별 필수 도구를 설치한 뒤 저장소 루트에서 다음 명령을 실행하세요.

```sh
cargo run --locked -p burrow
```

- **macOS** — 대신 [`cargo xtask try`](build.md)로 설치하고 여세요. 서명한 `/Applications/Burrow.app` 하나만 남기고 켜진 권한을 알려 줍니다. 요청이 뜨면 **Burrow**에 손쉬운 사용과 입력 모니터링을 허용하세요. 디버그 빌드와 릴리스 빌드는 이 권한을 함께 씁니다.
- **Windows** — 빌드한 실행 파일을 여세요. 입력과 텍스트 클립보드 어댑터는 구현됐습니다. 미리 보기를 내기 전에 실제 컴퓨터 두 대에서 검증하는 일이 남았습니다.
- **Linux** — GPUI 창은 Wayland와 X11을 대상으로 합니다. 이 빌드는 입력 잡기, 입력 넣기와 시스템 클립보드 공유를 지원하지 않습니다.

공유는 자동으로 시작됩니다. [짝을 맺기](pairing.md) 전에 [복사한 텍스트](clipboard.md)를 어느 컴퓨터에서 받아야 하는지 확인하세요.

## Apple silicon용 미리 보기 <!-- Apple silicon preview -->

[미리 보기](release.md)가 나오면 [다운로드 페이지](https://burrow.xiyo.dev/download/)에 ZIP과 `sums.txt`가 표시됩니다.
두 컴퓨터에서 같은 미리 보기를 사용하세요.

`shasum -a 256 FILE`에서 `FILE`을 ZIP 파일 이름으로 바꿔 실행하세요. 결과를 `sums.txt`의 같은 파일 이름 옆에 있는
해시와 비교하세요. 다르면 중단하세요. 같으면 압축을 풀고 Burrow.app을 여세요.

앱에는 임시 서명만 있고 Developer ID 서명이나 Apple 공증은 없습니다.
macOS가 앱을 확인할 수 없다면 [Apple의 첫 실행 안내](https://support.apple.com/en-us/102445)를 참고하세요.
