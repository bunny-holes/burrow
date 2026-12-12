# Burrow의 구성 <!-- How Burrow fits together -->

`burrow` 실행 파일은 한 프로세스에서 GPUI 창과 코어를 함께 실행합니다.
각 컴퓨터가 연결을 듣고 걸 수 있습니다. 짝마다 한쪽이 카드 배치를 정하고 어느 쪽이든 입력을 보낼 수 있습니다.

## 컴퓨터 놓기 따라가기 <!-- Follow a placement -->

1. 책상에서 **놓기**를 누르면 이 컴퓨터에서 칸을 고르는 단계가 시작됩니다. 칸을 고르면 코어로 `Msg::Place`를 보냅니다.
2. `burrow-app`의 `run`이 메시지를 읽고 현재 시각과 상태를 `update`로 넘깁니다. `burrow-domain`의 책상이 그 칸에 컴퓨터를 놓을 수 있는지 정합니다.
3. 효과는 어댑터가 할 일을 나타냅니다. 짝을 맺을 때는 전송 어댑터가 요청을 나릅니다. 수락하면 저장 어댑터가 책상을 보관합니다.
4. 상태가 바뀌면 프레젠터가 스냅숏을 받습니다. 책상 화면은 뷰가 그릴 수 있는 값으로 바꿉니다.

## 코드 찾기 <!-- Find the code -->

| 크레이트 | 담당 |
| --- | --- |
| `burrow-domain` | 책상, 선반, 짝 맺기 값, 가장자리와 입력 |
| `burrow-app` | 상태 전이, 효과, 포트와 코어 루프 |
| `burrow-discovery`, `burrow-net` | 접선을 통한 근처 찾기와 TLS를 쓰는 QUIC 연결 |
| `burrow-input`, `burrow-clipboard` | 시스템 입력과 텍스트 클립보드 |
| `burrow-store` | 저장한 책상과 신원 |
| `burrow-ui` | 사선으로 그린 GPUI 화면, 뷰와 알림 |
| `burrow-testkit` | 가짜 구현, 계약 시험과 구조 시험 |
| `burrow` | 진입점, 어댑터 연결, 런타임과 시계 |

의존성 선택은 [아키텍처 노트](../../design/ARCHITECTURE.md)를, 화면과 뷰의 경계는 [UI 노트](../../design/UI.md)를 보세요.
