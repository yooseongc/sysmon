use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Gauge};

pub fn render_gauge(title: &str, percent: f64, color: Color) -> Gauge<'_> {
    let clamped = percent.clamp(0.0, 100.0);
    let label = format!("{clamped:.1}%");
    Gauge::default()
        .block(Block::default().title(title.to_string()).borders(Borders::ALL))
        .gauge_style(Style::default().fg(color).bg(Color::DarkGray))
        .percent(clamped as u16)
        .label(label)
}

pub fn format_bytes(bytes: f64) -> String {
    if bytes >= 1_073_741_824.0 {
        format!("{:.1} GB", bytes / 1_073_741_824.0)
    } else if bytes >= 1_048_576.0 {
        format!("{:.1} MB", bytes / 1_048_576.0)
    } else if bytes >= 1024.0 {
        format!("{:.1} KB", bytes / 1024.0)
    } else {
        format!("{:.0} B", bytes)
    }
}

pub fn format_kb(kb: u64) -> String {
    if kb >= 1_048_576 {
        format!("{:.1} GB", kb as f64 / 1_048_576.0)
    } else if kb >= 1024 {
        format!("{:.1} MB", kb as f64 / 1024.0)
    } else {
        format!("{} KB", kb)
    }
}
