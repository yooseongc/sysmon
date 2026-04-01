use anyhow::Result;
use std::process::Command;

#[derive(Clone)]
pub struct KernelLogEntry {
    pub timestamp: String,
    pub facility: String,
    pub level: LogLevel,
    pub service: String,
    pub message: String,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Emergency,
    Alert,
    Critical,
    Error,
    Warning,
    Notice,
    Info,
    Debug,
}

impl LogLevel {
    pub fn label(self) -> &'static str {
        match self {
            LogLevel::Emergency => "EMERG",
            LogLevel::Alert => "ALERT",
            LogLevel::Critical => "CRIT",
            LogLevel::Error => "ERR",
            LogLevel::Warning => "WARN",
            LogLevel::Notice => "NOTICE",
            LogLevel::Info => "INFO",
            LogLevel::Debug => "DEBUG",
        }
    }
}

pub fn read() -> Result<Vec<KernelLogEntry>> {
    // Try dmesg with ISO timestamps and decoded facility/level
    let output = Command::new("dmesg")
        .args(["--time-format", "iso", "--decode"])
        .output()
        .or_else(|_| {
            // Fallback: --ctime for older kernels (CentOS 7)
            Command::new("dmesg").args(["-T", "--decode"]).output()
        })
        .or_else(|_| Command::new("dmesg").output());

    let Ok(output) = output else {
        return Ok(vec![KernelLogEntry {
            timestamp: String::new(),
            facility: String::new(),
            level: LogLevel::Warning,
            service: String::from("sysmon"),
            message: String::from("dmesg unavailable (permission denied or not found)"),
        }]);
    };

    if !output.status.success() && output.stdout.is_empty() {
        return Ok(vec![KernelLogEntry {
            timestamp: String::new(),
            facility: String::new(),
            level: LogLevel::Warning,
            service: String::from("sysmon"),
            message: format!("dmesg exited with status {}", output.status),
        }]);
    }

    let content = String::from_utf8_lossy(&output.stdout);
    let mut entries = vec![];

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        entries.push(parse_dmesg_line(line));
    }

    // Keep last 1000 entries
    if entries.len() > 1000 {
        entries = entries.split_off(entries.len() - 1000);
    }

    Ok(entries)
}

fn parse_dmesg_line(line: &str) -> KernelLogEntry {
    // dmesg --decode format: "facility:level : [timestamp] service: message"
    // e.g. "kern  :warn  : [2026-04-01T12:00:00,000000+09:00] ACPI: something happened"
    // or   "kern  :warn  : [Tue Apr  1 12:00:00 2026] ACPI: something happened"

    let (facility, level, rest) = if let Some(colon_bracket) = line.find(" : [") {
        let prefix = &line[..colon_bracket];
        let (facility, level) = parse_facility_level(prefix);
        (facility, level, &line[colon_bracket + 3..])
    } else if line.starts_with('[') {
        (String::from("kern"), LogLevel::Info, line)
    } else {
        return KernelLogEntry {
            timestamp: String::new(),
            facility: String::from("kern"),
            level: LogLevel::Info,
            service: String::new(),
            message: line.to_string(),
        };
    };

    // Parse timestamp from [...] portion
    let (timestamp, after_ts) = if rest.starts_with('[') {
        // Already stripped leading '[' via the split above
        if let Some(end) = rest.find(']') {
            let ts = rest[..end].trim().to_string();
            let msg = rest[end + 1..].trim().to_string();
            (ts, msg)
        } else {
            (String::new(), rest.to_string())
        }
    } else if let Some(end) = rest.find(']') {
        let ts = rest[..end].trim().to_string();
        let msg = rest[end + 1..].trim().to_string();
        (ts, msg)
    } else {
        (String::new(), rest.to_string())
    };

    // Extract service name from "service: message" pattern
    let (service, message) = extract_service(&after_ts);

    // Format timestamp: strip sub-second precision for display
    let timestamp = format_timestamp(&timestamp);

    KernelLogEntry {
        timestamp,
        facility,
        level,
        service,
        message,
    }
}

fn parse_facility_level(prefix: &str) -> (String, LogLevel) {
    // prefix looks like "kern  :warn" or "user  :info"
    let parts: Vec<&str> = prefix.split(':').collect();
    let facility = parts.first().map(|s| s.trim().to_string()).unwrap_or_default();
    let level_str = parts.get(1).map(|s| s.trim()).unwrap_or("");
    let level = match level_str {
        s if s.starts_with("emerg") => LogLevel::Emergency,
        s if s.starts_with("alert") => LogLevel::Alert,
        s if s.starts_with("crit") => LogLevel::Critical,
        s if s.starts_with("err") => LogLevel::Error,
        s if s.starts_with("warn") => LogLevel::Warning,
        s if s.starts_with("notice") => LogLevel::Notice,
        s if s.starts_with("info") => LogLevel::Info,
        s if s.starts_with("debug") => LogLevel::Debug,
        _ => LogLevel::Info,
    };
    (facility, level)
}

fn extract_service(msg: &str) -> (String, String) {
    // Pattern: "service_name: rest of message"
    // or "service_name[pid]: rest of message"
    // Service names typically: letters, digits, underscores, hyphens, dots, brackets
    if let Some(colon_pos) = msg.find(": ") {
        let candidate = &msg[..colon_pos];
        // Validate it looks like a service name (no spaces, reasonable length)
        if !candidate.is_empty()
            && candidate.len() <= 64
            && !candidate.contains(' ')
        {
            return (
                candidate.to_string(),
                msg[colon_pos + 2..].to_string(),
            );
        }
    }
    (String::new(), msg.to_string())
}

fn format_timestamp(ts: &str) -> String {
    // ISO format: "2026-04-01T12:00:00,000000+09:00" → "2026-04-01 12:00:00"
    if let Some(t_pos) = ts.find('T') {
        if ts.len() >= t_pos + 9 {
            let date = &ts[..t_pos];
            let time = &ts[t_pos + 1..t_pos + 9];
            return format!("{date} {time}");
        }
    }
    // ctime format or unknown — keep as-is
    ts.to_string()
}
