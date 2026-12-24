# Burrow

[English](README.md)

Burrow는 토끼가 땅속에 파는 굴을 뜻합니다. 같은 네트워크에 있는 여러 컴퓨터를 키보드 하나와 마우스 하나로 쓸 수 있습니다.

오른쪽에 있는 컴퓨터를 Burrow 책상에서도 오른쪽에 놓으세요. 화면 오른쪽 가장자리 너머로 포인터를 옮기면
옆 컴퓨터에서 이어서 일할 수 있습니다. 같은 변을 다시 넘으면 돌아옵니다. 어느 컴퓨터에서든 그 컴퓨터의
키보드나 마우스를 직접 쓰면 조종권을 가져옵니다.

[burrow.xiyo.dev](https://burrow.xiyo.dev/ko/)에서 책상, [화면 컨셉](design/CONCEPT.ko.md)과
[다운로드](https://burrow.xiyo.dev/ko/download/)를 확인하세요.

로컬에서 보려면 [`cargo xtask site`](docs/ko/build.md)를 실행하고 `target/site`를 정적 HTTP 서버로 여세요.
[안내서](docs/ko/README.md)와 [변경 기록](CHANGELOG.md)을 읽고 `/draft/`에서 한국어 화면 초안을
사용해 볼 수 있습니다. 초안에는 예시 컴퓨터가 표시됩니다.

## 주요 기능

Burrow 2.0은 `main` 브랜치에서 Rust와 GPUI로 새로 만드는 앱입니다.

| 항목 | 할 수 있는 일 |
| --- | --- |
| [책상](docs/ko/desk.md) | 근처에서 찾은 컴퓨터를 선반에서 꺼내 이 컴퓨터 주변에 배치합니다. |
| [짝 맺기](docs/ko/pairing.md) | 컴퓨터를 놓고 그 컴퓨터에서 여섯 자리 코드를 입력하면 Burrow가 짝을 기억합니다. |
| [입력](docs/ko/desk.md) | 공유하는 변을 넘어서 입력하고 클릭하거나 스크롤합니다. Mac에서는 트랙패드로 쓸어넘기거나 손가락을 오므리고 벌리거나 회전할 수 있습니다. |
| [클립보드](docs/ko/clipboard.md) | 복사한 텍스트와 그림을 짝을 맺고 연결된 모든 컴퓨터에 보냅니다. |
| [디버그](docs/ko/diagnostics.md) | 지연 시간, 수신 포트와 마지막 클립보드 크기를 확인합니다. |

macOS와 Windows에서 입력과 클립보드를 공유합니다. Linux는 아직 지원하지 않습니다.
일부 컨트롤도 비활성 상태입니다. [설정](docs/ko/settings.md)을 참고하세요.

## 설치

첫 2.0 미리 보기는 Apple silicon Mac용입니다. Windows에서는 [소스에서 빌드하세요](#소스에서-빌드하기).
공개된 미리 보기 파일은 [다운로드 페이지](https://burrow.xiyo.dev/ko/download/)에서 확인할 수 있습니다.
두 컴퓨터를 함께 업데이트하세요. 이 빌드는 `burrow/12`로 연결하므로 이전 빌드와 연결되지 않습니다.
운영체제별 안내는 [Burrow 설치](docs/ko/install.md)를 참고하세요.

## 개발 빌드 사용하기

1. 두 컴퓨터에서 같은 빌드를 실행하세요. Burrow를 열면 공유가 시작됩니다.
2. 선반에서 **놓기**를 누르고 이 컴퓨터 옆의 빈칸을 선택하세요. 다른 컴퓨터에서 코드를 입력하세요.
3. 공유하는 변을 넘으세요. 포인터를 되돌리려면 Burrow 메뉴나 Mac의 Dock 메뉴에서 **Bring the Pointer Back**을 고르거나
   왼쪽 Control, Shift, Alt, Meta 키를 함께 누르세요.
4. 전원 단추를 0.8초 동안 누르면 [클립보드 공유](docs/ko/clipboard.md)를 포함한 공유가 멈춥니다.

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
