# sysmon

A lightweight TUI system monitor for Linux, built with Rust. Designed for CentOS 7, Rocky Linux 8/9.

Single static binary (~1MB), no dependencies. Reads directly from `/proc` and `/sys`.

## Features

### System Monitor Mode (default)

| Tab | Key | Description |
|-----|-----|-------------|
| **CPU** | `1` | htop-style per-core bars, breakdown (usr/sys/irq/iow/stl), load avg, context switches, run queue. Collapsible thread view (`t`). Top 100 processes by CPU. |
| **Memory** | `2` | Memory/swap gauges. Top 100 processes by memory with page faults and VMA count. |
| **Disk I/O** | `3` | Per-device IOPS, throughput, queue depth, %util. 5-min sparkline charts (2-column). |
| **Network** | `4` | Socket summary (ss -s style), conntrack, nfqueue. Per-interface traffic table with cursor selection. Interface details overlay (ethtool -S style). 5-min RX/TX sparkline charts (2-column). |
| **IRQ** | `5` | Per-IRQ interrupt rates with per-CPU breakdown. Active IRQs highlighted, inactive dimmed. |
| **Kernel Log** | `6` | dmesg viewer with absolute timestamps, log level filter, text/service filter. |

### Process Monitor Mode

```bash
sysmon -p 1234     # Monitor by PID
sysmon -n nginx    # Monitor by name
```

### Common Features

- 5-minute history (300 samples) with sparkline graphs
- htop-style cursor highlight in all lists
- Horizontal scroll for wide tables (`←→`)
- Text filter (`/`) and clear (`c`) on all list views
- Kernel process hide/show (`k`) on CPU/Memory tabs
- Page scroll (`PgUp/PgDn`), jump (`Home/End`)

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
# Build test images
docker compose build --no-cache test-centos7 test-rocky8 test-rocky9

# Run on Rocky Linux 8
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
| `1-6` | Jump to tab |
| `Tab` / `Shift+Tab` | Cycle tabs |
| `↑↓` | Scroll / select |
| `←→` | Horizontal scroll |
| `PgUp/PgDn` | Page scroll |
| `Home/End` | Jump to top/bottom |
| `/` | Filter |
| `c` | Clear filter |
| `k` | Toggle kernel processes |
| `t` | Toggle CPU thread view |
| `l` | Cycle log level (Kernel Log) |
| `Enter` | Interface details (Network) |
| `s` | Cycle sort (Process mode) |
| `q` / `Esc` | Quit |

## Requirements

- Rust 1.93+ (build only, via Docker)
- Linux kernel with `/proc` filesystem
- For full features: `dmesg` access (run with appropriate privileges)

## License

MIT
