# Burrow 설치 <!-- Install Burrow -->

## 1.x 안정판 <!-- Stable 1.x -->

[다운로드 페이지](https://burrow.xiyo.dev/download/)에서 파일을 고르세요. 빌드할 때 [최신 안정판](https://github.com/bunny-holes/burrow/releases/latest)을 읽어 옵니다.
다음은 [v1.28.1](https://github.com/bunny-holes/burrow/releases/tag/v1.28.1)의 파일입니다.

| 시스템 | 파일 | 여는 법 |
| --- | --- | --- |
| Apple silicon | `burrow-1.28.1-macos-arm64.dmg` | 디스크 이미지를 열고 Burrow를 응용 프로그램 폴더로 드래그하세요. |
| Intel Mac | `burrow-1.28.1-macos-x86_64.dmg` | 디스크 이미지를 열고 Burrow를 응용 프로그램 폴더로 드래그하세요. |
| Windows x64 | `burrow-1.28.1-win-x64.msi` | 설치 프로그램을 실행하세요. Visual C++ 런타임이 필요합니다. |
| Windows x64 | `burrow-1.28.1-win-x64-portable.zip` | 전체 압축을 풀고 `burrow.exe`를 실행하세요. |
| Windows x64 | `burrow-install.ps1` | 스크립트를 검토하고 PowerShell에서 실행하면 런타임과 최신 안정판 MSI를 설치합니다. |
| Ubuntu Resolute x86_64 | `burrow-1.28.1-ubuntu-resolute-x86_64.deb` | 패키지 설치 프로그램으로 DEB 파일을 여세요. |

받은 파일을 열기 전에 같은 릴리스의 `sums.txt`를 받으세요. macOS에서는 `shasum -a 256 FILE`,
PowerShell에서는 `Get-FileHash FILE -Algorithm SHA256`, Ubuntu에서는 `sha256sum FILE`에서 `FILE`을 파일 이름으로 바꾸세요.
결과를 그 이름 옆의 SHA-256 값과 비교하고 다르면 중단하세요.

macOS 앱은 Developer ID 서명과 Apple 공증을 받지 않았습니다. macOS가 개발자를 확인할 수 없다면 먼저 한 번 열어 보세요.
출처를 신뢰하고 파일을 확인한 경우에만 **시스템 설정 → 개인정보 보호 및 보안**에서 **그래도 열기**를 선택하고 확인하세요.
[Apple의 첫 실행 안내](https://support.apple.com/en-us/102445)를 참고하세요.

이후 내용은 2.0을 다룹니다. 두 컴퓨터에서 같은 세대를 사용하세요. 새 Rust 앱은 Deskflow에서 갈라진 1.x와 연결할 수 없습니다.

## 소스에서 2.0 써 보기 <!-- Try 2.0 from source -->

같은 네트워크의 컴퓨터 두 대에서 `next`의 [같은 커밋을 빌드하세요](build.md).
사용하는 플랫폼에 [2.0 사전 릴리스](release.md)가 나오기 전까지는 소스에서 빌드하세요.
macOS 미리 보기 워크플로는 임시 서명만 한 Apple silicon용 ZIP을 만듭니다.
위 방법대로 파일을 확인한 후 압축을 풀고 Burrow.app을 여세요.
창에 표시된 버전은 그에 해당하는 릴리스가 아직 없어도 빌드를 식별합니다.

- **macOS** — 앱 번들을 실행하세요. 요청이 뜨면 손쉬운 사용과 입력 모니터링을 허용하세요. 디버그 번들은 **Burrow Dev**라는 이름으로 별도 권한을 씁니다.
- **Windows** — 빌드한 실행 파일을 여세요. 입력과 텍스트 클립보드 어댑터는 구현됐습니다. 미리 보기를 내기 전에 실제 컴퓨터 두 대에서 검증하는 일이 남았습니다.
- **Linux** — GPUI 창은 Wayland와 X11을 대상으로 합니다. 이 빌드는 입력 잡기, 입력 넣기와 시스템 클립보드 공유를 지원하지 않습니다.

공유는 자동으로 시작됩니다. [짝을 맺기](pairing.md) 전에 [복사한 텍스트](clipboard.md)를 어느 컴퓨터에서 받아야 하는지 확인하세요.
