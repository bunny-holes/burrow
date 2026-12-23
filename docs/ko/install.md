# Burrow 설치 <!-- Install Burrow -->

## 소스에서 2.0 써 보기 <!-- Try 2.0 from source -->

예전 디버그 빌드에서 맺은 짝을 유지하려면 처음 실행하기 전에 [변경 기록](../../CHANGELOG.md)에 따라 파일을 옮기세요.

사용하는 플랫폼에 첫 미리 보기가 나오기 전까지는 두 컴퓨터에서 `main`의 [같은 커밋을 빌드하세요](build.md).
두 컴퓨터를 같은 네트워크에 연결하세요. rustup과 플랫폼별 필수 도구를 설치한 뒤 저장소 루트에서 다음 명령을 실행하세요.

```sh
cargo run --locked -p burrow
```

- **macOS** — 대신 [`cargo xtask try`](build.md)로 설치하고 여세요. 서명한 `/Applications/Burrow.app` 하나만 남기고 켜진 권한을 알려 줍니다. 요청이 뜨면 **Burrow**에 손쉬운 사용과 입력 모니터링을 허용하세요. 디버그 빌드와 릴리스 빌드는 이 권한을 함께 씁니다.
- **Windows** — 먼저 아래 "Windows 서비스"대로 Burrow 서비스를 설치하고, `burrow`로 책상을 여세요. 입력과 텍스트 클립보드 어댑터는 구현됐습니다. 미리 보기를 내기 전에 실제 컴퓨터 두 대에서 검증하는 일이 남았습니다.
- **Linux** — GPUI 창은 Wayland와 X11을 대상으로 합니다. 이 빌드는 입력 잡기, 입력 넣기와 시스템 클립보드 공유를 지원하지 않습니다.

공유는 자동으로 시작됩니다. [짝을 맺기](pairing.md) 전에 [복사한 텍스트](clipboard.md)를 어느 컴퓨터에서 받아야 하는지 확인하세요.

## Windows 서비스 <!-- Windows service -->

Windows에서 `burrow`는 창만 엽니다. Burrow의 코어는 **Burrow** 서비스 안에서 SYSTEM으로, 컴퓨터 자체 화면에 보이는 세션에서 돕니다.
그래서 원격 데스크톱으로 로그인해 있어도 다른 컴퓨터의 입력은 그 화면에 닿고, 잠금 화면, 로그인 화면과 권한 상승 창에도 닿습니다.

빌드한 뒤 **관리자 권한으로 실행**한 터미널에서 다음을 실행하세요.

```powershell
cargo build --locked -p burrow
target\debug\burrow.exe service install
```

`service install`은 Burrow 1.x와 Burrow라는 이름의 다른 서비스를 지우고, 프로그램을 `C:\Program Files\Burrow\burrow.exe`로 복사하고,
모든 네트워크 프로필에서 그 프로그램으로 들어오는 연결을 허용하는 방화벽 규칙 **Burrow**를 더하고, 서비스(자동 시작, LocalSystem,
실패하면 다시 시작)를 등록해 시작합니다. 빌드할 때마다 다시 실행해 새 프로그램을 두세요.

창과 서비스가 같은 빌드를 쓰도록 `"C:\Program Files\Burrow\burrow.exe"`로 책상을 여세요. 컴퓨터 화면에서든 원격 데스크톱으로든
그 컴퓨터에 로그인한 사람이면 열 수 있고, 창은 한 번에 하나만 열립니다. 창을 연 채 원격 데스크톱 연결이 시작되거나 끝나도 창은
그대로 있습니다. 서비스가 지금 화면에 보이는 세션에서 코어를 시작하는 몇 초 동안만 모든 컴퓨터가 오프라인으로 보입니다.
서비스가 돌지 않을 때처럼 보여 줄 책상이 없으면 창이 까닭을 알려 줍니다.

원격 데스크톱에서는 Burrow를 설정할 수 있지만, 다른 컴퓨터의 포인터와 키 입력은 원격 데스크톱 창이 아니라 컴퓨터 자체 화면으로 갑니다.
아무도 로그인하지 않았을 때는 창이 없지만, 다른 컴퓨터의 입력은 로그인 화면에 닿습니다.

- `burrow service status`는 서비스가 도는지, 어떤 프로그램을 돌리는지, 화면에 어느 세션이 있는지 말합니다.
- `burrow service uninstall`은 서비스를 멈추고 서비스, 방화벽 규칙과 프로그램을 지웁니다. 이 컴퓨터의 신원과 책상은
  `%ProgramData%\io.github.bunny-holes.burrow`에 남습니다([설정](settings.md) 참고).

## Apple silicon용 미리 보기 <!-- Apple silicon preview -->

[미리 보기](release.md)가 나오면 [다운로드 페이지](https://burrow.xiyo.dev/download/)에 ZIP과 `sums.txt`가 표시됩니다.
두 컴퓨터에서 같은 미리 보기를 사용하세요.

`shasum -a 256 FILE`에서 `FILE`을 ZIP 파일 이름으로 바꿔 실행하세요. 결과를 `sums.txt`의 같은 파일 이름 옆에 있는
해시와 비교하세요. 다르면 중단하세요. 같으면 압축을 풀고 Burrow.app을 여세요.

앱에는 임시 서명만 있고 Developer ID 서명이나 Apple 공증은 없습니다.
macOS가 앱을 확인할 수 없다면 [Apple의 첫 실행 안내](https://support.apple.com/en-us/102445)를 참고하세요.
