# 문제 해결 <!-- Troubleshooting -->

## 선반이 비어 있을 때 <!-- The shelf is empty -->

두 컴퓨터가 같은 네트워크에 있고 공유가 켜졌는지 확인하세요. 툴바의 **포트**도 확인하세요.
[자동 범위](settings.md)의 포트에서 연결을 들을 수 있어야 근처 찾기가 시작됩니다.
카드가 흐리게 보이면 **되살리기**를 누르세요. 계속 문제가 있으면 [터미널 기록](diagnostics.md)에서 수신이나 근처 찾기 오류를 확인하세요.

## 컴퓨터가 보이지만 연결되지 않을 때 <!-- The computers appear but cannot connect -->

양쪽에서 같은 빌드를 실행하세요. 개발 빌드의 통신 규약은 `burrow/14`입니다.
통신 규약 버전이 다르면 연결되지 않습니다. 거절 메시지와 함께 카드가 선반으로 돌아오면 [다시 놓고](pairing.md) 2분 안에 새 코드를 입력하세요.

## 포인터가 이 화면에 머물 때 <!-- The pointer stays on this screen -->

카드가 한 변을 공유하고 둘 다 연결됐는지 확인하세요. **조종 중**에 **No access**가 뜨는지 보세요.
양쪽 책상에서 빠진 권한을 확인하세요. 해당 Mac에서 **시스템 설정 → 개인정보 보호 및 보안**을 열고
손쉬운 사용과 입력 모니터링에서 **Burrow**를 켜세요. 상세 패널 아래의 단추와 **Burrow** 메뉴가 그 화면을 엽니다.
Burrow는 2초마다 다시 시도합니다.
입력 모니터링은 Burrow가 다시 시작해야 적용됩니다. macOS가 물으면 **종료 및 다시 열기**를, 아니면 책상의 **Restart Burrow**를 누르세요.
다시 빌드한 뒤 macOS가 권한을 또 묻거나 시스템 설정에 Burrow가 여럿 보이면 [`cargo xtask dev`](build.md)로 설치하세요.
서명한 사본 하나만 남기고 켜진 권한을 알려 줍니다. 처음부터 다시 하려면 `--reset-permissions`를 붙이세요.
Mac끼리 시험할 때는 유니버설 컨트롤도 포인터를 움직이고 있는지 확인하세요. Linux는 아직 지원하지 않습니다.

## 클립보드는 되는데 포인터가 넘어가지 않을 때 <!-- The clipboard works but the pointer does not cross -->

Mac에서 Burrow를 새 미리 보기로 바꾼 뒤에 생깁니다. 컴퓨터는 연결되고 복사한 텍스트도 넘어오지만 포인터가 가장자리에서
멈춥니다. [기록](diagnostics.md)에는 `input access changed status=MissingBoth`가 남습니다. 두 스위치가 켜져 있는 것처럼
보여도 macOS는 손쉬운 사용과 입력 모니터링을 예전 빌드에 준 채로 두고 있습니다.

**시스템 설정 → 개인정보 보호 및 보안 → 손쉬운 사용**을 열고 목록에서 **Burrow**를 선택해 **−**로 빼세요.
**+**로 응용 프로그램 폴더의 Burrow.app을 다시 넣고 켜세요. **입력 모니터링**에서도 똑같이 하세요.
macOS가 요구하면 Burrow를 종료하고 다시 여세요. 미리 보기를 바꿀 때마다 생기는 까닭은 [Burrow 설치](install.md)에 있습니다.

## Wi-Fi에 연결된 Mac에서 포인터가 멈칫하거나 튈 때 <!-- The pointer stutters or jumps from a Mac on Wi-Fi -->

알려진 macOS 문제입니다. Mac에는 Wi-Fi 무선 장치가 하나뿐입니다. AirDrop이 켜져 있으면 macOS는 근처의 Apple 기기를
찾으려고 그 장치를 네트워크 채널에서 계속 잠깐씩 떼어 내고, 그동안 패킷은 기다립니다. 그래서 다른 컴퓨터의 포인터가
최대 0.1초쯤 멈췄다가 튑니다. 튀면서 공유하는 변에 닿으면 포인터가 Mac으로 돌아옵니다. 한 Mac에서 ping 3,000번을
재 보니 AirDrop이 켜져 있을 때는 약 9%가 50–138 ms 걸렸고, 끄자 21 ms를 넘은 것이 하나도 없었습니다.

상대 컴퓨터와 Wi-Fi로 연결되어 있고 AirDrop이 켜져 있으면 Burrow의 상세 패널 아래에 안내가 표시됩니다.
**Open AirDrop & Handoff** 단추는 시스템 설정에서 해당 화면을 열기만 하며 설정은 바꾸지 않습니다.

Burrow를 쓰는 동안에는 AirDrop을 끄세요. **제어 센터**에서 **AirDrop**을 끄거나, **시스템 설정 › 일반 › AirDrop 및 Handoff ›
AirDrop**을 **아무도 없음**으로 두세요. 필요할 때 다시 켜면 됩니다. 이더넷으로 연결한 Mac은 영향을 받지 않습니다.

## 트랙패드 제스처가 Mac에서만 작동하거나 아무 반응이 없을 때 <!-- A trackpad gesture stays on the Mac or has no effect -->

Mac에서 포인터를 공유하는 변 너머로 옮긴 다음 제스처를 시작하세요. **시스템 설정 › 트랙패드**에서
제스처와 손가락 수를 확인하세요. macOS가 시스템 쓸어넘기기를 Burrow에 전달하지 않으면 Mac에서만 작동합니다.
Ctrl과 마우스 휠로 확대되는 콘텐츠 위에서 손가락을 벌려 보세요. Windows에서 쓸어넘기기는 손가락을 뗄 때 작동하고,
짧게 쓸다가 되돌리면 아무것도 하지 않으며, 데스크톱을 전환하려면 가상 데스크톱이 둘 이상 있어야 합니다.
Burrow가 넣은 입력을 Windows가 거절하면 로그에 입력의 종류와 함께 `the OS refused input put in here`가 남습니다.
Windows는 Mac의 제스처를 받을 수 있지만 보낼 수는 없습니다.

## 키가 눌린 채 남거나 두 커서가 함께 움직일 때 <!-- A key seems stuck or both cursors move -->

보내는 컴퓨터에서 [왼쪽 보조 키 네 개](desk.md)로 입력을 놓으세요. 받는 컴퓨터의 키보드나 마우스를 직접 사용해 보세요.
필요하면 전원 단추를 길게 눌러 공유를 멈추세요. 백그라운드의 Mac은 다른 컴퓨터를 조종하는 중에도 자기 커서가 보일 수 있습니다.

## 붙여 넣으면 이전 텍스트가 나올 때 <!-- Paste gives the previous text -->

짧은 일반 텍스트를 복사하고 [디버그](diagnostics.md)의 `clip`을 확인하세요. 1 MiB를 넘으면 받는 쪽 내용이 그대로 남습니다.
일부 앱은 복사한 내용을 비공개로 표시합니다. [클립보드 공유 안내](clipboard.md)를 참고하세요.
