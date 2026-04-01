# sysmon 요구사항

## 공통

- Rust 1.93 + musl 정적 빌드 (edition 2024)
- 타겟 OS: CentOS 7, Rocky Linux 8, Rocky Linux 9
- Docker 컨테이너 기반 빌드 + distro별 실행 확인 컨테이너
- TUI: ratatui + crossterm, tokio 비동기
- 두 가지 모드: 시스템 모니터링 (기본) / 프로세스 모니터링 (`-p PID` / `-n name`)
- 데이터 소스: /proc, /sys 직접 파싱
- 5분(300초) 히스토리, 1초 단위 sparkline 그래프
- 반응형 레이아웃 (<80: 1열, 80-160: 2열, >160: 3열)
- 임계값 알림 (CPU>90, MEM>90, Disk %util>90, Swap>80 → 탭 제목 빨간색)

---

## CPU 탭 [1]

- [x] htop 스타일 코어별 색상 바 (접기/펴기 `t`)
- [x] CPU breakdown + Load avg + RunQ + CS/s
- [x] 5분 sparkline
- [x] Top 100 프로세스 (PID, UID, S, CPU%, MEM, VIRT, THR, R/s, W/s, minF, majF, VMA, cmdline)
- [x] 프로세스 트리 뷰 (`T` 키 토글, ppid 기반 들여쓰기)
- [x] 프로세스 생성/종료 이벤트 표시
- [x] 필터 `/`, 커널 프로세스 토글 `k`, 가로 스크롤 `←→`

## Memory 탭 [2]

- [x] 메모리/스왑 게이지 (임계값 색상)
- [x] 메모리 상세 분해: App + Buffers + Cached + Slab
- [x] Slab: reclaimable / unreclaimable + Top slabs (/proc/slabinfo)
- [x] Page Cache: active(file) / inactive(file)
- [x] 5분 sparkline
- [x] Top 100 프로세스 by MEM (Swap 컬럼 포함)

## Disk I/O 탭 [3]

- [x] 디바이스별 테이블 + 반응형 sparkline (1/2/3열)
- [x] Per-process disk I/O (R/s, W/s 컬럼)

## Network 탭 [4]

- [x] 소켓 요약 + conntrack + nfqueue
- [x] 인터페이스 테이블 (커서 선택)
- [x] 인터페이스 상세 오버레이 (Enter)
- [x] 반응형 sparkline (1/2/3열)

## Connections 탭 [5] (신규)

- [x] TCP 상태 분포 요약 (ESTABLISHED, TIME_WAIT, LISTEN 등)
- [x] TCP 연결 테이블 (Local, Remote, State, PID, Process)
- [x] /proc/net/tcp + tcp6 파싱, IPv4/IPv6 지원
- [x] Socket inode → PID 매핑 (/proc/[pid]/fd 스캔)
- [x] 커서 + 스크롤 + 필터 + 가로 스크롤

## IRQ 탭 [6]

- [x] 반응형 CPU 열 수 (터미널 너비 기반)
- [x] 스크롤 + 필터 + 가로 스크롤

## Kernel Log 탭 [7]

- [x] dmesg 뷰어 + 절대 시간 + 서비스명 파싱
- [x] 레벨 필터 + 텍스트 필터

## 프로세스 모니터링 모드

- [x] 스크롤 + 커서 + 정렬 + 필터

## 공통 키바인딩

- `1-7`: 탭, `Tab/Shift+Tab`: 순환
- `↑↓`: 스크롤, `←→`: 가로 스크롤, `PgUp/PgDn`: 페이지, `Home/End`: 처음/끝
- `/`: 필터, `c`: 필터 초기화, `k`: 커널 프로세스, `t`: 스레드 뷰, `T`: 트리 뷰
- `Enter`: 인터페이스 상세 (Network), `s`: 정렬 (Process mode)
- `q/Esc/Ctrl+C`: 종료
