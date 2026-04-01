use anyhow::Result;
use std::fs;

#[derive(Clone, Default)]
pub struct MemoryData {
    pub total_kb: u64,
    pub available_kb: u64,
    pub free_kb: u64,
    pub buffers_kb: u64,
    pub cached_kb: u64,
    pub used_kb: u64,
    pub used_percent: f64,
    pub swap_total_kb: u64,
    pub swap_free_kb: u64,
    pub swap_used_kb: u64,
    pub swap_used_percent: f64,
}

pub fn read() -> Result<MemoryData> {
    let content = fs::read_to_string("/proc/meminfo")?;
    let mut data = MemoryData::default();

    for line in content.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }
        let value: u64 = parts[1].parse().unwrap_or(0);
        match parts[0] {
            "MemTotal:" => data.total_kb = value,
            "MemFree:" => data.free_kb = value,
            "MemAvailable:" => data.available_kb = value,
            "Buffers:" => data.buffers_kb = value,
            "Cached:" => data.cached_kb = value,
            "SwapTotal:" => data.swap_total_kb = value,
            "SwapFree:" => data.swap_free_kb = value,
            _ => {}
        }
    }

    data.used_kb = data.total_kb.saturating_sub(data.available_kb);
    data.used_percent = if data.total_kb > 0 {
        data.used_kb as f64 / data.total_kb as f64 * 100.0
    } else {
        0.0
    };

    data.swap_used_kb = data.swap_total_kb.saturating_sub(data.swap_free_kb);
    data.swap_used_percent = if data.swap_total_kb > 0 {
        data.swap_used_kb as f64 / data.swap_total_kb as f64 * 100.0
    } else {
        0.0
    };

    Ok(data)
}
