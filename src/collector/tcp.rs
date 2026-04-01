use anyhow::Result;
use std::collections::HashMap;
use std::fs;

#[derive(Clone)]
pub struct TcpConnection {
    pub local_addr: String,
    pub remote_addr: String,
    pub state: u8,
    pub state_name: &'static str,
    pub tx_queue: u32,
    pub rx_queue: u32,
    pub uid: u32,
    pub inode: u64,
    pub pid: u32,
    pub process_name: String,
}

#[derive(Clone, Default)]
pub struct TcpStateSummary {
    pub established: u32,
    pub syn_sent: u32,
    pub syn_recv: u32,
    pub fin_wait1: u32,
    pub fin_wait2: u32,
    pub time_wait: u32,
    pub close_wait: u32,
    pub listen: u32,
    pub closing: u32,
    pub last_ack: u32,
    pub total: u32,
}

fn state_name(code: u8) -> &'static str {
    match code {
        0x01 => "ESTABLISHED",
        0x02 => "SYN_SENT",
        0x03 => "SYN_RECV",
        0x04 => "FIN_WAIT1",
        0x05 => "FIN_WAIT2",
        0x06 => "TIME_WAIT",
        0x07 => "CLOSE",
        0x08 => "CLOSE_WAIT",
        0x09 => "LAST_ACK",
        0x0A => "LISTEN",
        0x0B => "CLOSING",
        _ => "UNKNOWN",
    }
}

fn tally_state(summary: &mut TcpStateSummary, code: u8) {
    summary.total += 1;
    match code {
        0x01 => summary.established += 1,
        0x02 => summary.syn_sent += 1,
        0x03 => summary.syn_recv += 1,
        0x04 => summary.fin_wait1 += 1,
        0x05 => summary.fin_wait2 += 1,
        0x06 => summary.time_wait += 1,
        0x08 => summary.close_wait += 1,
        0x09 => summary.last_ack += 1,
        0x0A => summary.listen += 1,
        0x0B => summary.closing += 1,
        _ => {}
    }
}

/// Parse an IPv4 address:port from /proc/net/tcp hex format (e.g. "0100007F:1F90")
fn parse_ipv4_addr(hex: &str) -> Option<String> {
    let (addr_hex, port_hex) = hex.split_once(':')?;
    let addr = u32::from_str_radix(addr_hex, 16).ok()?;
    let port = u16::from_str_radix(port_hex, 16).ok()?;
    // /proc/net/tcp stores IPv4 in native (little-endian on x86) byte order
    let a = (addr & 0xFF) as u8;
    let b = ((addr >> 8) & 0xFF) as u8;
    let c = ((addr >> 16) & 0xFF) as u8;
    let d = ((addr >> 24) & 0xFF) as u8;
    Some(format!("{a}.{b}.{c}.{d}:{port}"))
}

/// Parse an IPv6 address:port from /proc/net/tcp6 hex format.
/// The address is 32 hex chars representing 4 little-endian u32 groups.
fn parse_ipv6_addr(hex: &str) -> Option<String> {
    let (addr_hex, port_hex) = hex.split_once(':')?;
    if addr_hex.len() != 32 {
        return None;
    }
    let port = u16::from_str_radix(port_hex, 16).ok()?;

    // Parse 4 groups of 8 hex chars, each as a little-endian u32
    let g0 = u32::from_str_radix(&addr_hex[0..8], 16).ok()?;
    let g1 = u32::from_str_radix(&addr_hex[8..16], 16).ok()?;
    let g2 = u32::from_str_radix(&addr_hex[16..24], 16).ok()?;
    let g3 = u32::from_str_radix(&addr_hex[24..32], 16).ok()?;

    // Convert each group from native byte order to network byte order (big-endian)
    let g0 = g0.swap_bytes();
    let g1 = g1.swap_bytes();
    let g2 = g2.swap_bytes();
    let g3 = g3.swap_bytes();

    // Check if this is an IPv4-mapped IPv6 address (::ffff:a.b.c.d)
    if g0 == 0 && g1 == 0 && g2 == 0x0000_ffff {
        let a = ((g3 >> 24) & 0xFF) as u8;
        let b = ((g3 >> 16) & 0xFF) as u8;
        let c = ((g3 >> 8) & 0xFF) as u8;
        let d = (g3 & 0xFF) as u8;
        return Some(format!("::ffff:{a}.{b}.{c}.{d}:{port}"));
    }

    // Format as full IPv6
    let words: [u16; 8] = [
        (g0 >> 16) as u16, g0 as u16,
        (g1 >> 16) as u16, g1 as u16,
        (g2 >> 16) as u16, g2 as u16,
        (g3 >> 16) as u16, g3 as u16,
    ];
    let addr_str = words.iter()
        .map(|w| format!("{w:04x}"))
        .collect::<Vec<_>>()
        .join(":");
    Some(format!("[{addr_str}]:{port}"))
}

/// Build a map of socket inode -> (pid, process_name) by scanning /proc/[pid]/fd
fn build_inode_pid_map() -> HashMap<u64, (u32, String)> {
    let mut map = HashMap::new();
    let Ok(entries) = fs::read_dir("/proc") else { return map };

    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid_str) = name.to_str() else { continue };
        let Ok(pid) = pid_str.parse::<u32>() else { continue };

        let fd_dir = format!("/proc/{pid}/fd");
        let Ok(fds) = fs::read_dir(&fd_dir) else { continue };

        // Read comm once per process, only if we find socket inodes
        let mut comm: Option<String> = None;

        for fd_entry in fds.flatten() {
            let Ok(link) = fs::read_link(fd_entry.path()) else { continue };
            let Some(link_str) = link.to_str() else { continue };

            if let Some(inode_str) = link_str.strip_prefix("socket:[").and_then(|s| s.strip_suffix(']')) {
                if let Ok(inode) = inode_str.parse::<u64>() {
                    let process_name = comm.get_or_insert_with(|| {
                        let comm_path = format!("/proc/{pid}/comm");
                        fs::read_to_string(&comm_path)
                            .map(|s| s.trim().to_string())
                            .unwrap_or_default()
                    });
                    map.insert(inode, (pid, process_name.clone()));
                }
            }
        }
    }

    map
}

fn parse_tcp_file(
    path: &str,
    is_ipv6: bool,
    inode_map: &HashMap<u64, (u32, String)>,
    connections: &mut Vec<TcpConnection>,
    summary: &mut TcpStateSummary,
) {
    let Ok(content) = fs::read_to_string(path) else { return };

    for line in content.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 10 {
            continue;
        }

        let local_hex = fields[1];
        let remote_hex = fields[2];
        let state_hex = fields[3];
        let queue_hex = fields[4]; // tx_queue:rx_queue
        let uid_str = fields[7];
        let inode_str = fields[9];

        let local_addr = if is_ipv6 {
            parse_ipv6_addr(local_hex)
        } else {
            parse_ipv4_addr(local_hex)
        };
        let remote_addr = if is_ipv6 {
            parse_ipv6_addr(remote_hex)
        } else {
            parse_ipv4_addr(remote_hex)
        };

        let (Some(local_addr), Some(remote_addr)) = (local_addr, remote_addr) else { continue };

        let state = u8::from_str_radix(state_hex, 16).unwrap_or(0);
        let uid: u32 = uid_str.parse().unwrap_or(0);
        let inode: u64 = inode_str.parse().unwrap_or(0);

        let (tx_queue, rx_queue) = if let Some((tx, rx)) = queue_hex.split_once(':') {
            (
                u32::from_str_radix(tx, 16).unwrap_or(0),
                u32::from_str_radix(rx, 16).unwrap_or(0),
            )
        } else {
            (0, 0)
        };

        let (pid, process_name) = inode_map
            .get(&inode)
            .cloned()
            .unwrap_or((0, String::new()));

        tally_state(summary, state);

        connections.push(TcpConnection {
            local_addr,
            remote_addr,
            state,
            state_name: state_name(state),
            tx_queue,
            rx_queue,
            uid,
            inode,
            pid,
            process_name,
        });
    }
}

pub fn read() -> Result<(Vec<TcpConnection>, TcpStateSummary)> {
    let inode_map = build_inode_pid_map();
    let mut connections = Vec::new();
    let mut summary = TcpStateSummary::default();

    parse_tcp_file("/proc/net/tcp", false, &inode_map, &mut connections, &mut summary);
    parse_tcp_file("/proc/net/tcp6", true, &inode_map, &mut connections, &mut summary);

    Ok((connections, summary))
}
