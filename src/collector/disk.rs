use anyhow::Result;
use std::fs;

#[derive(Clone)]
pub struct RawDiskData {
    pub name: String,
    pub reads_completed: u64,
    pub sectors_read: u64,
    pub writes_completed: u64,
    pub sectors_written: u64,
    pub io_in_progress: u64,
    pub io_ms: u64,
}

#[derive(Clone)]
pub struct DiskData {
    pub name: String,
    pub read_iops: f64,
    pub write_iops: f64,
    pub read_bytes_per_sec: f64,
    pub write_bytes_per_sec: f64,
    pub io_in_progress: u64,
    pub io_util_percent: f64,
}

pub fn read_raw() -> Result<Vec<RawDiskData>> {
    let content = fs::read_to_string("/proc/diskstats")?;
    let mut disks = vec![];

    for line in content.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 14 {
            continue;
        }
        let name = parts[2].to_string();
        // Skip partitions (only show whole devices and device-mapper)
        if name.chars().last().map_or(false, |c| c.is_ascii_digit())
            && !name.starts_with("dm-")
            && !name.starts_with("nvme")
        {
            // Check if it looks like a partition (e.g. sda1)
            let base: String = name.chars().take_while(|c| !c.is_ascii_digit()).collect();
            if base != name {
                continue;
            }
        }
        // Skip loop and ram devices
        if name.starts_with("loop") || name.starts_with("ram") {
            continue;
        }

        disks.push(RawDiskData {
            name,
            reads_completed: parts[3].parse().unwrap_or(0),
            sectors_read: parts[5].parse().unwrap_or(0),
            writes_completed: parts[7].parse().unwrap_or(0),
            sectors_written: parts[9].parse().unwrap_or(0),
            io_in_progress: parts[11].parse().unwrap_or(0),
            io_ms: parts[12].parse().unwrap_or(0),
        });
    }

    Ok(disks)
}

pub fn calculate(prev: &[RawDiskData], curr: &[RawDiskData], interval_secs: f64) -> Vec<DiskData> {
    let mut result = vec![];
    for c in curr {
        if let Some(p) = prev.iter().find(|p| p.name == c.name) {
            let reads = c.reads_completed.saturating_sub(p.reads_completed) as f64;
            let writes = c.writes_completed.saturating_sub(p.writes_completed) as f64;
            let sectors_r = c.sectors_read.saturating_sub(p.sectors_read) as f64;
            let sectors_w = c.sectors_written.saturating_sub(p.sectors_written) as f64;
            let io_ms_delta = c.io_ms.saturating_sub(p.io_ms) as f64;

            result.push(DiskData {
                name: c.name.clone(),
                read_iops: reads / interval_secs,
                write_iops: writes / interval_secs,
                read_bytes_per_sec: sectors_r * 512.0 / interval_secs,
                write_bytes_per_sec: sectors_w * 512.0 / interval_secs,
                io_in_progress: c.io_in_progress,
                io_util_percent: (io_ms_delta / (interval_secs * 1000.0) * 100.0).min(100.0),
            });
        }
    }
    result
}
