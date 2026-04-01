use anyhow::Result;
use std::fs;

#[derive(Clone)]
pub struct RawCpuData {
    pub total: CpuTimes,
    pub cores: Vec<CpuTimes>,
    pub context_switches: u64,
    pub procs_running: u64,
    pub procs_blocked: u64,
}

#[derive(Clone, Default)]
pub struct CpuTimes {
    pub user: u64,
    pub nice: u64,
    pub system: u64,
    pub idle: u64,
    pub iowait: u64,
    pub irq: u64,
    pub softirq: u64,
    pub steal: u64,
}

impl CpuTimes {
    fn total(&self) -> u64 {
        self.user + self.nice + self.system + self.idle + self.iowait + self.irq + self.softirq + self.steal
    }

}

#[derive(Clone, Default)]
pub struct CpuBreakdown {
    pub user: f64,
    pub nice: f64,
    pub system: f64,
    pub irq: f64,
    pub softirq: f64,
    pub steal: f64,
    pub iowait: f64,
    pub idle: f64,
}

#[derive(Clone, Default)]
pub struct CpuData {
    pub total_usage: f64,
    pub breakdown: CpuBreakdown,
    pub cores: Vec<CoreData>,
    pub context_switches_per_sec: f64,
    pub procs_running: u64,
    pub procs_blocked: u64,
    pub load_avg_1: f64,
    pub load_avg_5: f64,
    pub load_avg_15: f64,
}

#[derive(Clone, Default)]
pub struct CoreData {
    pub id: usize,
    pub usage: f64,
    pub breakdown: CpuBreakdown,
}

pub fn read_raw() -> Result<RawCpuData> {
    let content = fs::read_to_string("/proc/stat")?;
    let mut total = CpuTimes::default();
    let mut cores = vec![];
    let mut context_switches = 0u64;
    let mut procs_running = 0u64;
    let mut procs_blocked = 0u64;

    for line in content.lines() {
        if line.starts_with("cpu ") {
            total = parse_cpu_line(line);
        } else if line.starts_with("cpu") {
            cores.push(parse_cpu_line(line));
        } else if line.starts_with("ctxt ") {
            context_switches = line.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        } else if line.starts_with("procs_running ") {
            procs_running = line.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        } else if line.starts_with("procs_blocked ") {
            procs_blocked = line.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        }
    }

    Ok(RawCpuData { total, cores, context_switches, procs_running, procs_blocked })
}

pub fn read_loadavg() -> Result<(f64, f64, f64)> {
    let content = fs::read_to_string("/proc/loadavg")?;
    let parts: Vec<&str> = content.split_whitespace().collect();
    Ok((
        parts.first().and_then(|s| s.parse().ok()).unwrap_or(0.0),
        parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0.0),
        parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(0.0),
    ))
}

fn parse_cpu_line(line: &str) -> CpuTimes {
    let parts: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|s| s.parse().ok())
        .collect();

    CpuTimes {
        user: parts.first().copied().unwrap_or(0),
        nice: parts.get(1).copied().unwrap_or(0),
        system: parts.get(2).copied().unwrap_or(0),
        idle: parts.get(3).copied().unwrap_or(0),
        iowait: parts.get(4).copied().unwrap_or(0),
        irq: parts.get(5).copied().unwrap_or(0),
        softirq: parts.get(6).copied().unwrap_or(0),
        steal: parts.get(7).copied().unwrap_or(0),
    }
}

fn calc_breakdown(prev: &CpuTimes, curr: &CpuTimes) -> CpuBreakdown {
    let total_delta = curr.total().saturating_sub(prev.total());
    if total_delta == 0 {
        return CpuBreakdown::default();
    }
    let d = |c: u64, p: u64| -> f64 { c.saturating_sub(p) as f64 / total_delta as f64 * 100.0 };
    CpuBreakdown {
        user: d(curr.user, prev.user),
        nice: d(curr.nice, prev.nice),
        system: d(curr.system, prev.system),
        irq: d(curr.irq, prev.irq),
        softirq: d(curr.softirq, prev.softirq),
        steal: d(curr.steal, prev.steal),
        iowait: d(curr.iowait, prev.iowait),
        idle: d(curr.idle, prev.idle),
    }
}

pub fn calculate(prev: &RawCpuData, curr: &RawCpuData, interval_secs: f64) -> CpuData {
    let total_delta = curr.total.total().saturating_sub(prev.total.total());
    if total_delta == 0 {
        return CpuData::default();
    }

    let breakdown = calc_breakdown(&prev.total, &curr.total);
    let total_usage = 100.0 - breakdown.idle - breakdown.iowait;

    let cores = curr
        .cores
        .iter()
        .enumerate()
        .map(|(id, c)| {
            if let Some(p) = prev.cores.get(id) {
                let bd = calc_breakdown(p, c);
                let usage = 100.0 - bd.idle - bd.iowait;
                CoreData { id, usage, breakdown: bd }
            } else {
                // New core (hotplugged) — no previous data
                CoreData { id, usage: 0.0, breakdown: CpuBreakdown::default() }
            }
        })
        .collect();

    let context_switches_per_sec =
        curr.context_switches.saturating_sub(prev.context_switches) as f64 / interval_secs;

    let (load_avg_1, load_avg_5, load_avg_15) = read_loadavg().unwrap_or((0.0, 0.0, 0.0));

    CpuData {
        total_usage,
        breakdown,
        cores,
        context_switches_per_sec,
        procs_running: curr.procs_running,
        procs_blocked: curr.procs_blocked,
        load_avg_1,
        load_avg_5,
        load_avg_15,
    }
}
