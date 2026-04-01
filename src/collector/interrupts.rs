use anyhow::Result;
use std::fs;

#[derive(Clone)]
pub struct RawInterruptData {
    pub irqs: Vec<RawIrqLine>,
    pub num_cpus: usize,
}

#[derive(Clone)]
pub struct RawIrqLine {
    pub irq: String,
    pub counts: Vec<u64>,    // per-CPU counts
    pub device: String,
}

#[derive(Clone)]
pub struct InterruptData {
    pub irq: String,
    pub device: String,
    pub total_per_sec: f64,
    pub per_cpu_per_sec: Vec<f64>,
}

pub fn read_raw() -> Result<RawInterruptData> {
    let content = fs::read_to_string("/proc/interrupts")?;
    let mut lines = content.lines();

    // First line: CPU headers
    let header = lines.next().unwrap_or("");
    let num_cpus = header.split_whitespace().count();

    let mut irqs = vec![];
    for line in lines {
        let line = line.trim();
        if line.is_empty() { continue; }

        // Format: "IRQ_NUM: count0 count1 ... countN  type  device"
        let Some((irq_part, rest)) = line.split_once(':') else { continue };
        let irq = irq_part.trim().to_string();

        let parts: Vec<&str> = rest.split_whitespace().collect();
        if parts.len() < num_cpus { continue; }

        let counts: Vec<u64> = parts[..num_cpus]
            .iter()
            .filter_map(|s| s.parse().ok())
            .collect();

        // Everything after the counts is the device/type description
        let device = if parts.len() > num_cpus {
            parts[num_cpus..].join(" ")
        } else {
            String::new()
        };

        irqs.push(RawIrqLine { irq, counts, device });
    }

    Ok(RawInterruptData { irqs, num_cpus })
}

pub fn calculate(prev: &RawInterruptData, curr: &RawInterruptData, interval_secs: f64) -> Vec<InterruptData> {
    let mut result = vec![];

    for c in &curr.irqs {
        let per_cpu_per_sec: Vec<f64> = if let Some(p) = prev.irqs.iter().find(|p| p.irq == c.irq) {
            c.counts.iter().zip(p.counts.iter())
                .map(|(cc, pp)| cc.saturating_sub(*pp) as f64 / interval_secs)
                .collect()
        } else {
            vec![0.0; c.counts.len()]
        };

        let total_per_sec: f64 = per_cpu_per_sec.iter().sum();

        result.push(InterruptData {
            irq: c.irq.clone(),
            device: c.device.clone(),
            total_per_sec,
            per_cpu_per_sec,
        });
    }

    // Sort: active IRQs first (by total_per_sec desc), then inactive
    result.sort_by(|a, b| {
        b.total_per_sec.partial_cmp(&a.total_per_sec).unwrap_or(std::cmp::Ordering::Equal)
    });

    result
}
