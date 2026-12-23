# Burrow 설치 <!-- Install Burrow -->

두 컴퓨터에서 같은 미리 보기를 사용하고 같은 네트워크에 연결하세요. 예전 디버그 빌드에서 맺은 짝을 유지하려면
처음 실행하기 전에 [변경 기록](../../CHANGELOG.md)에 따라 파일을 옮기세요. 공유를 지원하는 컴퓨터에서는 공유가 자동으로
시작됩니다. [짝을 맺기](pairing.md) 전에 [복사한 내용](clipboard.md)을 어느 컴퓨터에서 받아야 하는지 확인하세요.

## 받은 파일 확인하기 <!-- Verify your download -->

[다운로드 페이지](https://burrow.xiyo.dev/download/)에서 내 컴퓨터에 맞는 압축 파일과 같은 미리 보기의 `sums.txt`를 받으세요.
다운로드 폴더에서 운영체제에 맞는 명령을 실행하세요. 아래 예시는 2.0.0-next.1 기준입니다.

- **macOS (Apple silicon)** — `shasum -a 256 burrow-2.0.0-next.1-macos-arm64.zip`
- **Linux (x86_64)** — `sha256sum burrow-2.0.0-next.1-linux-x86_64.tar.gz`

결과를 `sums.txt`에서 파일 이름이 정확히 일치하는 줄의 SHA-256 값과 비교하세요.
다르면 중단하세요. Windows를 사용하거나 아직 미리 보기가 없다면 [소스에서 빌드하세요](build.md).

## Apple silicon용 macOS <!-- macOS on Apple silicon -->

확인한 ZIP을 풀고 Burrow.app을 응용 프로그램 폴더로 옮긴 뒤 여세요. 이 미리 보기에는 임시 서명만 있고 Developer ID 서명과
Apple 공증은 없습니다. macOS가 개발자를 확인할 수 없다면 [Apple의 첫 실행 안내](https://support.apple.com/en-us/102445)를
따르세요. 출처를 신뢰하고 파일을 확인한 경우에만 처음 열어 본 뒤 **시스템 설정 → 개인정보 보호 및 보안**에서
**그래도 열기**를 선택하고 확인하세요.

키보드와 마우스를 공유하려면 요청이 뜰 때 **Burrow**에 **손쉬운 사용**과 **입력 모니터링**을 허용하세요.
임시 서명한 빌드를 교체하면 권한을 다시 허용해야 할 수 있습니다.

## x86_64용 Linux <!-- Linux on x86_64 -->

Linux에서는 창을 열고 근처 컴퓨터를 찾아 짝을 맺을 수 있습니다. 키보드, 마우스, 클립보드 공유는 아직 지원하지 않습니다.

X11 또는 Wayland 데스크톱에서 glibc 2.35 이상, Fontconfig, X11/XCB, xkbcommon, Wayland 클라이언트 라이브러리와
Vulkan 드라이버가 필요합니다. Mesa를 쓰는 Ubuntu 22.04라면 다음과 같이 실행에 필요한 패키지를 설치하고
확인한 압축 파일을 풀어 일반 사용자로 실행하세요.

```sh
sudo apt install libfontconfig1 libx11-6 libx11-xcb1 libxcb1 libxkbcommon-x11-0 \
  libwayland-client0 libwayland-cursor0 libvulkan1 mesa-vulkan-drivers
tar -xzf burrow-2.0.0-next.1-linux-x86_64.tar.gz
cd burrow-2.0.0-next.1-linux-x86_64
./burrow
```

가상 머신처럼 그래픽 드라이버 없이 X11을 쓰면 Mesa 23 이하에서 창이 검게 나옵니다. Ubuntu 22.04의 Mesa가 23.2입니다.
이때는 Wayland 세션을 쓰거나 Mesa 24.0 이상인 시스템을 쓰세요.

데스크톱 실행 항목과 아이콘을 설치하려면 해당 폴더의 `README.txt`를 참고하세요.

## 소스에서 2.0 써 보기 <!-- Try 2.0 from source -->

두 컴퓨터에서 `main`의 [같은 커밋을 빌드하세요](build.md). Linux에서는 저장소 루트에서 `cargo run --locked -p burrow`를
실행하세요. macOS에서는 [`cargo xtask try`](build.md)로 서명한 `/Applications/Burrow.app` 하나만 유지하세요.
Windows에서는 아래 설명대로 서비스를 먼저 설치하세요.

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
