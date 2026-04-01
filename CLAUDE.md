# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

sysmon is a Rust TUI system monitoring tool for Linux (CentOS 7, Rocky Linux 8/9). Two modes:
- **System mode** (default): 6 tabs — CPU, Memory, Disk I/O, Network, IRQ, Kernel Log
- **Process mode** (`-p PID` or `-n name`): Monitor specific processes

All data comes from `/proc` and `/sys` — no external tool dependency. Statically linked with musl (~1MB binary).

## Build & Development

All builds run inside Docker. No Makefile.

```bash
# Full build (always use --no-cache for reliable rebuilds)
docker build --no-cache --target builder -t sysmon-builder -f Dockerfile.build .
docker run --rm -v ./output:/output sysmon-builder \
  sh -c "cp /app/target/x86_64-unknown-linux-musl/release/sysmon /output/sysmon"

# Test on target distros
docker compose build --no-cache test-centos7 test-rocky8 test-rocky9
docker run --rm -it --privileged --pid host sysmon-test-rocky8 sysmon
```

**Important**: Always use `--no-cache` for Docker builds. Cached layers can silently use stale binaries when compilation fails.

## Architecture

```
src/
├── main.rs             # Entry point, terminal setup/teardown, main loop (tokio)
├── app.rs              # App state, mode/tab management, key handling, data collection
├── event.rs            # Terminal event polling (Tick / Key / Resize)
├── collector/          # /proc and /sys parsers — read_raw() + calculate(prev, curr) pattern
│   ├── cpu.rs          # /proc/stat, /proc/loadavg
│   ├── memory.rs       # /proc/meminfo
│   ├── disk.rs         # /proc/diskstats
│   ├── network.rs      # /proc/net/dev, sockstat, conntrack, nfqueue, /sys/class/net
│   ├── process.rs      # /proc/[pid]/stat,status,maps
│   ├── interrupts.rs   # /proc/interrupts
│   └── kernel_log.rs   # dmesg
└── ui/
    ├── system.rs       # All 6 tab renderers + shared helpers
    ├── process.rs      # Process mode renderer
    └── common.rs       # format_bytes, format_kb
```

### Key Constraints

- **Rust 1.93, edition 2024** — Cargo.toml. Note: Rust 1.93 treats `ref` in pattern matching as error (edition 2024 semantics). Use `let (k, v) = &tuple` instead of `let (ref k, v) = tuple`.
- **musl static linking** — `x86_64-unknown-linux-musl` target
- **No mouse capture** — disabled for terminal compatibility
- **5-minute history** — 300 samples at 1s for sparklines
- **2-column chart layout** — Disk and Network sparkline boxes arranged in 2 columns

### Keyboard Shortcuts (System Mode)

| Key | Scope | Action |
|-----|-------|--------|
| `1-6` | Global | Jump to tab |
| `Tab/Shift+Tab` | Global | Cycle tabs |
| `q/Esc/Ctrl+C` | Global | Quit |
| `↑↓` | All lists | Scroll with cursor highlight |
| `←→` | CPU/Mem/IRQ | Horizontal scroll |
| `PgUp/PgDn` | All lists | Page scroll (20 rows) |
| `Home/End` | CPU/Mem | Jump to top/bottom |
| `/` | CPU/Mem/IRQ/Log/Proc | Enter filter mode |
| `c` | CPU/Mem/IRQ/Log | Clear filter |
| `k` | CPU/Mem | Toggle kernel process visibility |
| `t` | CPU | Toggle per-core thread view |
| `l` | Kernel Log | Cycle log level filter |
| `Enter` | Network | Toggle interface details overlay |
| `s` | Process mode | Cycle sort column |
