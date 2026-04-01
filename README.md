# sysmon

A lightweight TUI system monitor for Linux, built with Rust. Designed for CentOS 7, Rocky Linux 8/9.

Single static binary (~1.2MB), no dependencies. Reads directly from `/proc` and `/sys`.

## Features

### 7 Tabs in System Monitor Mode

| Tab | Key | Highlights |
|-----|-----|------------|
| **CPU** | `1` | htop-style per-core bars (collapsible), load avg, context switches, run queue. Process tree view (`T`). Top 100 by CPU with per-process disk I/O. Process birth/death events. |
| **Memory** | `2` | Memory/swap gauges. Detailed breakdown: App + Buffers + Cached + Slab. Top slabs from /proc/slabinfo. Per-process swap usage. |
| **Disk I/O** | `3` | Per-device IOPS, throughput, queue depth, %util. 5-min sparkline charts. |
| **Network** | `4` | Socket summary (ss -s style), conntrack, nfqueue. Interface details overlay (ethtool -S style). |
| **Connections** | `5` | TCP connection table with state distribution. IPv4/IPv6. Socket-to-PID mapping. Filter and search. |
| **IRQ** | `6` | Per-IRQ interrupt rates with per-CPU breakdown. Active IRQs highlighted. |
| **Kernel Log** | `7` | dmesg viewer with timestamps, log level filter, text/service filter. |

### Process Monitor Mode

```bash
sysmon -p 1234     # Monitor by PID
sysmon -n nginx    # Monitor by name
```

### Common Features

- **5-minute history** with sparkline graphs (300 samples at 1s)
- **htop-style cursor** in all list views
- **Horizontal scroll** for wide tables (`←→`)
- **Text filter** (`/`) and clear (`c`) on all lists
- **Kernel process toggle** (`k`) on CPU/Memory
- **Process tree view** (`T`) with parent-child hierarchy
- **Responsive layout**: 1/2/3 column charts based on terminal width
- **Threshold alerts**: Tab titles turn red when CPU>90%, MEM>90%, Disk %util>90%
- **Process events**: Track process birth/death in real-time

## Build

Requires Docker. Binary is statically linked with musl.

```bash
# Build
docker build --no-cache --target builder -t sysmon-builder -f Dockerfile.build .
docker run --rm -v ./output:/output sysmon-builder \
  sh -c "cp /app/target/x86_64-unknown-linux-musl/release/sysmon /output/sysmon"

# Verify
file output/sysmon
# ELF 64-bit LSB pie executable, x86-64, static-pie linked, stripped
```

## Test

```bash
docker compose build --no-cache test-centos7 test-rocky8 test-rocky9
docker run --rm -it --privileged --pid host sysmon-test-rocky8 sysmon
```

## Usage

```
sysmon [OPTIONS]

Options:
  -p, --pid <PID>            Monitor a specific process by PID
  -n, --name <NAME>          Monitor a specific process by name
  -i, --interval <INTERVAL>  Refresh interval in milliseconds [default: 1000]
  -h, --help                 Print help
```

## Keyboard Shortcuts

| Key | Action |
|-----|--------|
| `1-7` | Jump to tab |
| `Tab` / `Shift+Tab` | Cycle tabs |
| `↑↓` | Scroll / select |
| `←→` | Horizontal scroll |
| `PgUp/PgDn` | Page scroll |
| `Home/End` | Jump to top/bottom |
| `/` | Filter |
| `c` | Clear filter |
| `k` | Toggle kernel processes (CPU/Memory) |
| `t` | Toggle CPU core view |
| `T` | Toggle process tree view (CPU) |
| `l` | Cycle log level (Kernel Log) |
| `Enter` | Interface details (Network) |
| `s` | Cycle sort (Process mode) |
| `q` / `Esc` | Quit |

## Architecture

```
src/
├── main.rs              # Entry point, terminal setup
├── app.rs               # App state, tabs, key handling, data collection
├── event.rs             # Event polling
├── collector/           # /proc parsers (read_raw + calculate pattern)
│   ├── cpu.rs           # CPU usage, load, context switches
│   ├── memory.rs        # Memory, swap, slab, page cache
│   ├── disk.rs          # Disk I/O
│   ├── network.rs       # Network interfaces, conntrack, nfqueue, sockets
│   ├── tcp.rs           # TCP connections, state summary, PID mapping
│   ├── process.rs       # Processes, disk I/O, cmdline, swap, tree
│   ├── interrupts.rs    # IRQ rates
│   └── kernel_log.rs    # dmesg
└── ui/
    ├── system.rs        # All 7 tab renderers
    ├── process.rs       # Process monitor mode
    └── common.rs        # Format utilities
```

## License

MIT
