# 알림, 기록과 디버그 <!-- Notices, Log and Debug -->

## 알림 <!-- Notices -->

창이 활성일 때는 오른쪽 위를, 다른 앱이 앞에 있을 때는 시스템 알림을 확인하세요.
Burrow는 근처 컴퓨터 발견, 연결과 연결 끊김, 클립보드 용량 초과, 짝 요청과 짝 끊김을 알립니다.
짝 요청은 대화창을 엽니다. 화면 가장자리를 넘을 때는 알리지 않습니다.

3초 안에 여러 컴퓨터에서 같은 일이 생기면 알림 하나로 묶습니다. 근처에서 찾은 컴퓨터는 Burrow가 도는 동안
한 번만 알리고, 10초 안에 다시 이어진 연결은 알리지 않습니다.

## 툴바와 디버그 <!-- Toolbar and Debug -->

**연결됨**은 책상의 다른 컴퓨터 중 몇 대가 연결됐는지 표시합니다. **지연**은 현재 가장 느린 왕복 시간입니다.
어느 연결인지 보려면 아래 줄의 파형 기호를 누르세요. 다시 누르면 떠 있는 디버그 창이 닫힙니다.

- 연결마다 그래프와 최근 왕복 시간이 밀리초로 표시됩니다. 대시는 아직 측정 중이라는 뜻일 수 있습니다.
- `tls`는 키 교환 방식, `port`는 선택한 포트입니다. 지문은 이 컴퓨터의 것입니다.
- `clip`은 마지막 클립보드 출처와 크기입니다. `rev` 등 일부 칸은 실제 값이 없습니다.

## 기록 <!-- Log -->

기록 탭에는 아직 실시간 기록이 없습니다. Burrow는 진단 내용을 표준 오류에 씁니다. macOS의 Burrow.app은
`~/Library/Logs/Burrow/burrow.log`에도 쓰며, 콘솔 앱의 로그 보고서에서 볼 수 있습니다. 시작할 때마다 새 파일을 쓰고
그 전 것은 `burrow.previous.log`로 남깁니다. 기본 수준은 `info`입니다. 네트워크 내용을 더 보려면 POSIX 셸에서 다음 명령을 실행하세요.

```sh
BURROW_LOG=burrow_net=debug,info cargo xtask dev
```

Mac에서는 설치해 여는 앱에 수준을 전합니다.

Windows에서 Burrow는 콘솔 창을 열지 않습니다. 기록은 `%LOCALAPPDATA%\Burrow\logs\burrow.log`에도 쓰고,
직전 실행의 기록은 같은 곳에 `burrow.previous.log`로 남깁니다. 시작하다 멈춘 오류도 이 파일에 있습니다.
Burrow가 도는 동안 기록을 따라 보려면 PowerShell을 쓰세요.

```powershell
Get-Content -Wait "$env:LOCALAPPDATA\Burrow\logs\burrow.log"
```

수준을 정하려면 Burrow를 시작하기 전에 `BURROW_LOG`를 설정하세요. 예: `$env:BURROW_LOG = "burrow_net=debug,info"`.

Windows의 서비스와 서비스가 돌리는 코어에는 터미널이 없습니다. 둘은 관리자가 읽을 수 있는 `%ProgramData%\io.github.bunny-holes.burrow`에
`service.log`와 `core.log`를 씁니다. 4 MiB를 넘은 파일은 다음에 프로세스가 시작할 때 `<이름>.old`로 남습니다. 수준을 바꾸려면
`BURROW_LOG`를 시스템 환경 변수로 두고 서비스를 다시 시작하세요(`Restart-Service Burrow`).

발췌한 기록은 공유하기 전에 검토하세요. 컴퓨터 이름, 주소, 로컬 경로를 지우고 신원 파일은 보고서에 넣지 마세요.
