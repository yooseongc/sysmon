use anyhow::Result;
use std::fs;

#[derive(Clone)]
pub struct RawProcessData {
    pub pid: u32,
    pub uid: u32,
    pub name: String,
    pub state: char,
    pub ppid: u32,
    pub utime: u64,
    pub stime: u64,
    pub vsize: u64,
    pub rss_pages: i64,
    pub num_threads: u64,
    pub minflt: u64,
    pub majflt: u64,
    pub starttime: u64,
    pub io_read_bytes: u64,
    pub io_write_bytes: u64,
}

#[derive(Clone)]
pub struct ProcessData {
    pub pid: u32,
    pub uid: u32,
    pub name: String,
    pub state: char,
    pub ppid: u32,
    pub cmdline: String,
    pub cpu_percent: f64,
    pub rss: u64,       // in KB
    pub vsize: u64,     // in KB
    pub threads: u64,
    pub minflt_per_sec: f64,
    pub majflt_per_sec: f64,
    pub vma_count: u32,
    pub read_bytes_per_sec: f64,
    pub write_bytes_per_sec: f64,
    pub swap_kb: u64,
    pub starttime: u64,
}

pub fn read_raw() -> Result<Vec<RawProcessData>> {
    let mut processes = vec![];
    let entries = fs::read_dir("/proc")?;

    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid_str) = name.to_str() else { continue };
        let Ok(pid) = pid_str.parse::<u32>() else { continue };

        let stat_path = format!("/proc/{pid}/stat");
        let Ok(content) = fs::read_to_string(&stat_path) else { continue };

        // Read UID from /proc/[pid]/status
        let uid = read_uid(pid);

        if let Some(mut proc_data) = parse_stat(pid, &content) {
            proc_data.uid = uid;

            // Read I/O stats from /proc/[pid]/io
            let (io_read, io_write) = read_io(pid);
            proc_data.io_read_bytes = io_read;
            proc_data.io_write_bytes = io_write;

            processes.push(proc_data);
        }
    }

    Ok(processes)
}

fn read_uid(pid: u32) -> u32 {
    let path = format!("/proc/{pid}/status");
    let Ok(content) = fs::read_to_string(&path) else { return 0 };
    for line in content.lines() {
        if line.starts_with("Uid:") {
            // Uid: real effective saved fs
            return line.split_whitespace()
                .nth(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
        }
    }
    0
}

fn parse_stat(pid: u32, content: &str) -> Option<RawProcessData> {
    // Format: pid (comm) state ppid pgrp ...
    // comm can contain spaces and parens, so find the last ')'
    let start = content.find('(')? + 1;
    let end = content.rfind(')')?;
    let name = content[start..end].to_string();
    let rest = &content[end + 2..]; // skip ") "
    let fields: Vec<&str> = rest.split_whitespace().collect();
    if fields.len() < 22 {
        return None;
    }

    // fields[0]=state, [1]=ppid, ..., [7]=minflt, [9]=majflt, [11]=utime, [12]=stime
    // [17]=num_threads, [20]=vsize, [21]=rss
    Some(RawProcessData {
        pid,
        uid: 0,
        name,
        state: fields[0].chars().next().unwrap_or('?'),
        ppid: fields[1].parse().unwrap_or(0),
        minflt: fields[7].parse().unwrap_or(0),
        majflt: fields[9].parse().unwrap_or(0),
        utime: fields[11].parse().unwrap_or(0),
        stime: fields[12].parse().unwrap_or(0),
        starttime: fields[19].parse().unwrap_or(0),
        vsize: fields[20].parse().unwrap_or(0),
        rss_pages: fields[21].parse().unwrap_or(0),
        num_threads: fields[17].parse().unwrap_or(0),
        io_read_bytes: 0,
        io_write_bytes: 0,
    })
}

pub fn read_vma_count(pid: u32) -> u32 {
    let maps_path = format!("/proc/{pid}/maps");
    fs::read_to_string(&maps_path)
        .map(|c| c.lines().count() as u32)
        .unwrap_or(0)
}

pub fn calculate(prev: &[RawProcessData], curr: &[RawProcessData], interval_secs: f64) -> Vec<ProcessData> {
    let page_size = 4096u64; // typical page size
    let clock_ticks = 100u64; // typical SC_CLK_TCK

    curr.iter()
        .map(|c| {
            let (cpu_percent, minflt_per_sec, majflt_per_sec, read_bytes_per_sec, write_bytes_per_sec) =
                if let Some(p) = prev.iter().find(|p| p.pid == c.pid) {
                    let utime_delta = c.utime.saturating_sub(p.utime);
                    let stime_delta = c.stime.saturating_sub(p.stime);
                    let cpu = (utime_delta + stime_delta) as f64 / (clock_ticks as f64 * interval_secs) * 100.0;
                    let minflt = c.minflt.saturating_sub(p.minflt) as f64 / interval_secs;
                    let majflt = c.majflt.saturating_sub(p.majflt) as f64 / interval_secs;
                    let read_bps = c.io_read_bytes.saturating_sub(p.io_read_bytes) as f64 / interval_secs;
                    let write_bps = c.io_write_bytes.saturating_sub(p.io_write_bytes) as f64 / interval_secs;
                    (cpu, minflt, majflt, read_bps, write_bps)
                } else {
                    (0.0, 0.0, 0.0, 0.0, 0.0)
                };

            ProcessData {
                pid: c.pid,
                uid: c.uid,
                name: c.name.clone(),
                state: c.state,
                ppid: c.ppid,
                cmdline: String::new(),
                cpu_percent,
                rss: (c.rss_pages.max(0) as u64) * page_size / 1024,
                vsize: c.vsize / 1024,
                threads: c.num_threads,
                minflt_per_sec,
                majflt_per_sec,
                vma_count: 0,
                read_bytes_per_sec,
                write_bytes_per_sec,
                swap_kb: 0,
                starttime: c.starttime,
            }
        })
        .collect()
}

fn read_io(pid: u32) -> (u64, u64) {
    let path = format!("/proc/{pid}/io");
    let Ok(content) = fs::read_to_string(&path) else { return (0, 0) };
    let mut read_bytes = 0u64;
    let mut write_bytes = 0u64;
    for line in content.lines() {
        if let Some(val) = line.strip_prefix("read_bytes: ") {
            read_bytes = val.trim().parse().unwrap_or(0);
        } else if let Some(val) = line.strip_prefix("write_bytes: ") {
            write_bytes = val.trim().parse().unwrap_or(0);
        }
    }
    (read_bytes, write_bytes)
}

pub fn read_cmdline(pid: u32) -> String {
    let path = format!("/proc/{pid}/cmdline");
    fs::read(&path)
        .map(|bytes| {
            bytes.split(|&b| b == 0)
                .filter(|b| !b.is_empty())
                .filter_map(|b| String::from_utf8(b.to_vec()).ok())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default()
}

pub fn read_process_swap(pid: u32) -> u64 {
    let path = format!("/proc/{pid}/status");
    fs::read_to_string(&path).ok().and_then(|content| {
        content.lines()
            .find(|l| l.starts_with("VmSwap:"))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse().ok())
    }).unwrap_or(0)
}
