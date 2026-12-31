<h1 align="center">
  <img src="crates/burrow/macos/icon.svg" width="90" alt=""><br>
  Burrow
</h1>

<p align="center"><strong>컴퓨터 간 키보드·마우스 공유</strong></p>
<p align="center">
  <a href="https://github.com/bunny-holes/burrow/releases/latest"><strong>Burrow 2.0.0 다운로드 · Mac 및 Windows</strong></a> ·
  <a href="https://burrow.xiyo.dev/ko/download/">설치 안내</a> ·
  <a href="https://burrow.xiyo.dev/draft/">데모 보기</a> ·
  <a href="docs/ko/README.md">사용 설명서</a> ·
  <a href="README.md">English</a>
</p>

[![노트북에서 옆 모니터로 건너가는 포인터와 두 컴퓨터가 함께 쓰는 키보드와 마우스](site/src/lib/desk.svg)](https://burrow.xiyo.dev/ko/)

Burrow는 같은 네트워크에 있는 컴퓨터끼리 키보드와 마우스를 공유하는 앱입니다.
포인터가 옆 화면으로 넘어가면 키보드 입력도 그 컴퓨터로 전환됩니다. 텍스트와 이미지도 컴퓨터 간에 복사할 수 있습니다.

## 빌드 선택하기

| 빌드 | 시작하는 법 |
| --- | --- |
| [2.0.0 정식판](https://burrow.xiyo.dev/ko/download/) | Apple Silicon Mac용 ZIP과 Windows x64용 EXE. [설치 및 파일 확인](docs/ko/install.md) |
| [개발판](docs/ko/build.md) | macOS와 Windows에서 `main`의 같은 커밋을 빌드하세요. Windows PC마다 [서비스](docs/ko/install.md)도 설치하세요. |

**모든 컴퓨터에 같은 버전을 설치하세요.** 2.0.0은 `burrow/14`를 사용하므로 next.1과 연결되지 않습니다.
next.1 사용자는 2.0.0을 직접 설치한 뒤 기존 짝을 확인하세요. [자동 업데이트](docs/ko/settings.md)는 기본으로 켜져 있습니다.
Linux에서는 아직 입력 공유를 지원하지 않습니다.

## 컴퓨터 두 대 연결하기

1. **네트워크 선택하기.** 신뢰할 수 있는 같은 네트워크에서 양쪽 모두 Burrow를 여세요. 도구 모음에 **Outside**가 보이면 **Make this a place**를 선택하세요.
2. **책상 배치하기.** 선반에서 상대 컴퓨터를 찾아 **Place**를 누르고 실제 위치와 같은 방향의 옆 칸에 놓으세요.
3. **[짝 맺기](docs/ko/pairing.md).** 상대 컴퓨터에서 이름을 확인하고 여섯 자리 코드를 입력하세요.

공유 중에 [복사한 텍스트와 그림](docs/ko/clipboard.md)은 **짝을 맺고 연결된 모든 컴퓨터**로 전송됩니다.
전원 단추를 0.8초 동안 누르면 공유가 멈춥니다. 포인터를 되찾으려면 왼쪽 Control, Shift, Alt, Meta 키를 함께 누르세요.

## 프로필과 원격 접속

### [장소별 프로필](docs/ko/desk.md)

집과 회사에서 각각 책상을 배치하면 Burrow가 네트워크를 알아보고 배치를 바꿉니다.
유선과 Wi-Fi를 같은 장소로 묶을 수 있습니다. 새 네트워크에서는 장소를 지정할 때까지 공유가 꺼져 있습니다.

### [Windows 원격 데스크톱(RDP)](docs/ko/desk.md)

원격 접속을 받을 수 있는 Windows PC와 연결한 뒤 원격 데스크톱을 켜고 **Open Remote Desktop**을 선택하세요.
Windows 계정으로 로그인하면 창 크기에 맞춰 화면이 열립니다. 창을 선택하면 키보드와 마우스 입력이 그쪽으로 전달됩니다.
원격 세션 안에서는 클립보드, 소리, 파일 전송과 다중 화면을 아직 지원하지 않습니다.

### VNC · 개발 중

VNC는 상대 컴퓨터의 모니터에 표시된 화면을 원격으로 조작하는 기능입니다.
2.0.0에서는 VNC로 연결할 수 없습니다.

## 소스에서 빌드하기

디버그 빌드와 릴리스 빌드는 신원 키와 책상, 권한을 함께 씁니다. 예전 디버그 빌드에서 맺은 짝을
유지하려면 처음 실행하기 전에 [변경 기록](CHANGELOG.md)에 따라 파일을 옮기세요.

rustup과 [운영체제별 필수 도구](docs/ko/build.md)를 설치한 다음 `main` 브랜치에서 실행하세요.

```sh
cargo xtask dev
```

팀의 Developer ID가 있는 Mac에서는 서명한 `/Applications/Burrow.app` 하나만 남겨 다음 빌드에도 권한이 유지됩니다
([Mac에서 빌드 써 보기](docs/ko/build.md)). 없으면 열어서 모양만 볼 수 있습니다.
개발 작업은 모두 이런 [cargo 명령](docs/ko/build.md)으로 합니다.

## 문서

[문서 목록](docs/ko/README.md)에서 설치, 화면 안내, 문제 해결, 구조, 빌드와 릴리스 안내를 찾을 수 있습니다.
[기여 규칙](AGENTS.md)도 참고하세요.

## 라이선스

Burrow 2.0의 라이선스는 [GPL-3.0-or-later](LICENSE)입니다.
`design/gpui/assets/fonts`의 글꼴은 OFL-1.1입니다. 사이트 일부는
[saseon](https://github.com/bunny-holes/saseon)의 [MIT 라이선스](LICENSES/MIT.txt)를 따릅니다.
파일별 라이선스는 [REUSE.toml](REUSE.toml)에 기록합니다.
