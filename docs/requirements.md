# sysmon 요구사항

## 공통

- Rust 1.93 + musl 정적 빌드 (edition 2024)
- 타겟 OS: CentOS 7, Rocky Linux 8, Rocky Linux 9
- Docker 컨테이너 기반 빌드 (Dockerfile.build) + distro별 실행 확인 컨테이너
- TUI: ratatui + crossterm, tokio 비동기
- 두 가지 모드: 시스템 모니터링 (기본) / 프로세스 모니터링 (`-p PID` / `-n name`)
- 데이터 소스: /proc, /sys 직접 파싱 (sysstat 의존 없음)
- 5분(300초) 히스토리, 1초 단위 sparkline 그래프
- 마우스 캡처 비활성화 (터미널 호환성)

---

## CPU 탭 [1]

- [x] htop 스타일 코어별 색상 바 (2열 레이아웃, 색상 범례 표시)
- [x] 전체 CPU breakdown (usr/sys/irq/iow/stl/idl)
- [x] Context switch/s, Run queue, Load average 1/5/15
- [x] 총 CPU 사용률 5분 sparkline
- [x] Top 100 프로세스 (스크롤, 필터, 커널 프로세스 토글)

## Memory 탭 [2]

- [x] 메모리/스왑 게이지
- [x] 메모리 사용률 5분 sparkline
- [x] Top 100 프로세스 by MEM (page fault, VMA 포함, 스크롤/필터/커널 토글)

## Disk I/O 탭 [3]

- [x] 디바이스별 테이블 (IOPS, throughput, IO Queue, %util)
- [x] 디바이스별 Read/Write sparkline (최대 4개)

## Network 탭 [4]

- [x] 소켓 요약 (TCP/UDP/RAW/FRAG — ss -s 스타일)
- [x] conntrack 연결 수 / 최대값
- [x] nfqueue 큐 상태
- [x] 인터페이스별 테이블 (선택 가능, ↑↓)
- [x] 인터페이스별 RX/TX sparkline (최대 8개)
- [x] 선택 인터페이스 상세 통계 오버레이 (Enter 토글, ethtool -S 스타일)

## Interrupts 탭 [5]

- [x] `/proc/interrupts` delta 표시
- [x] IRQ별 CPU별(최대 8열) 인터럽트/s
- [x] 활성 IRQ 상단 정렬, 비활성 dim 처리, 색상 강조
- [x] 스크롤 + 필터

## Kernel Log 탭 [6]

- [x] dmesg 기반, 절대 시간 표시
- [x] 서비스명 파싱 + 색상
- [x] 로그 레벨 필터 (`l`), 텍스트 필터 (`/`), 초기화 (`c`)
- [x] 스크롤 (↑↓, PgUp/PgDn)

## 프로세스 모니터링 모드

- [x] 프로세스 테이블 (정렬 `s`, 필터 `/`)
- [x] 시스템 CPU/MEM 요약 바

## 공통 키바인딩

- [x] `1-6`: 탭 이동, `Tab/Shift+Tab`: 순환
- [x] `↑↓`: 스크롤/선택, `PgUp/PgDn`: 20행 단위
- [x] `Home/End`: 처음/끝 (CPU/Mem 프로세스 테이블)
- [x] `/`: 필터 입력, `c`: 필터 초기화
- [x] `k`: 커널 프로세스 숨기기/보이기 (CPU/Mem)
- [x] `q/Esc/Ctrl+C`: 종료
