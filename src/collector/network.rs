use anyhow::Result;
use std::fs;
use std::path::Path;

#[derive(Clone)]
pub struct RawNetworkData {
    pub name: String,
    pub rx_bytes: u64,
    pub rx_packets: u64,
    pub rx_errors: u64,
    pub rx_drops: u64,
    pub tx_bytes: u64,
    pub tx_packets: u64,
    pub tx_errors: u64,
    pub tx_drops: u64,
}

#[derive(Clone)]
pub struct NetworkData {
    pub name: String,
    pub rx_bytes_per_sec: f64,
    pub tx_bytes_per_sec: f64,
    pub rx_packets_per_sec: f64,
    pub tx_packets_per_sec: f64,
    pub rx_errors: u64,
    pub tx_errors: u64,
    pub rx_drops: u64,
    pub tx_drops: u64,
}

pub fn read_raw() -> Result<Vec<RawNetworkData>> {
    let content = fs::read_to_string("/proc/net/dev")?;
    let mut interfaces = vec![];

    for line in content.lines().skip(2) {
        let line = line.trim();
        let Some((name, rest)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim().to_string();
        if name == "lo" {
            continue;
        }
        let parts: Vec<u64> = rest
            .split_whitespace()
            .filter_map(|s| s.parse().ok())
            .collect();
        if parts.len() < 16 {
            continue;
        }

        interfaces.push(RawNetworkData {
            name,
            rx_bytes: parts[0],
            rx_packets: parts[1],
            rx_errors: parts[2],
            rx_drops: parts[3],
            tx_bytes: parts[8],
            tx_packets: parts[9],
            tx_errors: parts[10],
            tx_drops: parts[11],
        });
    }

    Ok(interfaces)
}

pub fn calculate(prev: &[RawNetworkData], curr: &[RawNetworkData], interval_secs: f64) -> Vec<NetworkData> {
    let mut result = vec![];
    for c in curr {
        if let Some(p) = prev.iter().find(|p| p.name == c.name) {
            result.push(NetworkData {
                name: c.name.clone(),
                rx_bytes_per_sec: c.rx_bytes.saturating_sub(p.rx_bytes) as f64 / interval_secs,
                tx_bytes_per_sec: c.tx_bytes.saturating_sub(p.tx_bytes) as f64 / interval_secs,
                rx_packets_per_sec: c.rx_packets.saturating_sub(p.rx_packets) as f64 / interval_secs,
                tx_packets_per_sec: c.tx_packets.saturating_sub(p.tx_packets) as f64 / interval_secs,
                rx_errors: c.rx_errors,
                tx_errors: c.tx_errors,
                rx_drops: c.rx_drops,
                tx_drops: c.tx_drops,
            });
        }
    }
    result
}

#[derive(Clone, Default)]
pub struct ConntrackInfo {
    pub count: u64,
    pub max: u64,
}

pub fn read_conntrack() -> ConntrackInfo {
    let count = read_proc_u64("/proc/sys/net/netfilter/nf_conntrack_count");
    let max = read_proc_u64("/proc/sys/net/netfilter/nf_conntrack_max");
    ConntrackInfo { count, max }
}

#[derive(Clone)]
pub struct NfqueueInfo {
    pub queue_num: u16,
    pub peer_pid: u32,
    pub queue_total: u32,
    pub queue_dropped: u32,
}

pub fn read_nfqueue() -> Vec<NfqueueInfo> {
    let path = Path::new("/proc/net/netfilter/nfnetlink_queue");
    let Ok(content) = fs::read_to_string(path) else { return vec![] };
    // Format: queue_num peer_portid queue_total copy_mode copy_range queue_dropped ...
    content.lines().skip(1).filter_map(|line| {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 6 { return None; }
        Some(NfqueueInfo {
            queue_num: parts[0].parse().ok()?,
            peer_pid: parts[1].parse().ok()?,
            queue_total: parts[2].parse().ok()?,
            queue_dropped: parts[5].parse().ok()?,
        })
    }).collect()
}

fn read_proc_u64(path: &str) -> u64 {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

// ── Socket summary (like ss -s) ──────────────────────────────────────

#[derive(Clone, Default)]
pub struct SocketSummary {
    pub tcp_inuse: u64,
    pub tcp_orphan: u64,
    pub tcp_tw: u64,
    pub tcp_alloc: u64,
    pub tcp_mem_pages: u64,
    pub udp_inuse: u64,
    pub udp_mem_pages: u64,
    pub raw_inuse: u64,
    pub frag_inuse: u64,
    pub frag_memory: u64,
}

pub fn read_socket_summary() -> SocketSummary {
    let mut s = SocketSummary::default();

    // /proc/net/sockstat
    if let Ok(content) = fs::read_to_string("/proc/net/sockstat") {
        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            match parts.first().copied() {
                Some("TCP:") => {
                    s.tcp_inuse = find_kv(&parts, "inuse");
                    s.tcp_orphan = find_kv(&parts, "orphan");
                    s.tcp_tw = find_kv(&parts, "tw");
                    s.tcp_alloc = find_kv(&parts, "alloc");
                    s.tcp_mem_pages = find_kv(&parts, "mem");
                }
                Some("UDP:") => {
                    s.udp_inuse = find_kv(&parts, "inuse");
                    s.udp_mem_pages = find_kv(&parts, "mem");
                }
                Some("RAW:") => {
                    s.raw_inuse = find_kv(&parts, "inuse");
                }
                Some("FRAG:") => {
                    s.frag_inuse = find_kv(&parts, "inuse");
                    s.frag_memory = find_kv(&parts, "memory");
                }
                _ => {}
            }
        }
    }

    s
}

fn find_kv(parts: &[&str], key: &str) -> u64 {
    parts.iter()
        .position(|&p| p == key)
        .and_then(|i| parts.get(i + 1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

// ── Interface detailed stats (like ethtool -S) ──────────────────────

#[derive(Clone)]
pub struct InterfaceStats {
    pub name: String,
    pub speed: String,          // from /sys/class/net/<if>/speed
    pub mtu: u64,               // from /sys/class/net/<if>/mtu
    pub operstate: String,      // from /sys/class/net/<if>/operstate
    pub stats: Vec<(String, u64)>, // from /sys/class/net/<if>/statistics/*
}

pub fn read_interface_stats(iface: &str) -> Option<InterfaceStats> {
    let base = format!("/sys/class/net/{}", iface);
    if !Path::new(&base).exists() {
        return None;
    }

    let read_str = |name: &str| -> String {
        fs::read_to_string(format!("{}/{}", base, name))
            .unwrap_or_default()
            .trim()
            .to_string()
    };

    let speed_raw = read_str("speed");
    let speed = if speed_raw.is_empty() || speed_raw == "-1" {
        "unknown".to_string()
    } else {
        format!("{} Mbps", speed_raw)
    };

    let mtu: u64 = read_str("mtu").parse().unwrap_or(0);
    let operstate = read_str("operstate");

    // Read all statistics from /sys/class/net/<if>/statistics/
    let stats_dir = format!("{}/statistics", base);
    let mut stats = vec![];
    if let Ok(entries) = fs::read_dir(&stats_dir) {
        for entry in entries.flatten() {
            let key = entry.file_name().to_string_lossy().to_string();
            let val: u64 = fs::read_to_string(entry.path())
                .unwrap_or_default()
                .trim()
                .parse()
                .unwrap_or(0);
            if val > 0 {
                stats.push((key, val));
            }
        }
        stats.sort_by(|a, b| a.0.cmp(&b.0));
    }

    Some(InterfaceStats {
        name: iface.to_string(),
        speed,
        mtu,
        operstate,
        stats,
    })
}
