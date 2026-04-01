use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::app::{App, ProcessSort};
use super::common;

pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // summary bar
            Constraint::Length(3), // filter bar
            Constraint::Min(0),   // process table
            Constraint::Length(1), // status bar
        ])
        .split(area);

    render_summary(frame, app, chunks[0]);
    render_filter(frame, app, chunks[1]);
    render_table(frame, app, chunks[2]);
    render_status(frame, app, chunks[3]);
}

fn render_summary(frame: &mut Frame, app: &App, area: Rect) {
    let summary = Paragraph::new(Line::from(vec![
        Span::styled(" CPU: ", Style::default().fg(Color::Cyan)),
        Span::raw(format!("{:.1}%", app.cpu_data.total_usage)),
        Span::raw("   "),
        Span::styled("MEM: ", Style::default().fg(Color::Green)),
        Span::raw(format!(
            "{} / {} ({:.1}%)",
            common::format_kb(app.memory_data.used_kb),
            common::format_kb(app.memory_data.total_kb),
            app.memory_data.used_percent,
        )),
        Span::raw("   "),
        Span::styled("Processes: ", Style::default().fg(Color::Yellow)),
        Span::raw(format!("{}", app.processes.len())),
    ]))
    .block(Block::default().borders(Borders::ALL).title(" sysmon - Process Monitor "));
    frame.render_widget(summary, area);
}

fn render_filter(frame: &mut Frame, app: &App, area: Rect) {
    let style = if app.filter_editing {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };
    let cursor = if app.filter_editing { "│" } else { "" };
    let filter = Paragraph::new(format!(" /{}{}", app.process_filter, cursor))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Filter (/ to edit, Esc to finish)")
                .border_style(style),
        );
    frame.render_widget(filter, area);
}

fn render_table(frame: &mut Frame, app: &App, area: Rect) {
    let sort_indicator = |s: ProcessSort| -> &'static str {
        if s == app.process_sort { " ▼" } else { "" }
    };

    let block = Block::default().borders(Borders::ALL).title(format!(
        "Processes ({}) [{}/{}]",
        app.processes.len(),
        if app.processes.is_empty() { 0 } else { app.process_selected + 1 },
        app.processes.len(),
    ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height == 0 || inner.width == 0 { return; }

    // Header
    let hdr = format!(
        "{:>7} {:<20} {:>5} {:>7}{} {:>8}{} {:>8} {:>7}",
        format!("PID{}", sort_indicator(ProcessSort::Pid)),
        "Name", "State",
        "CPU%", sort_indicator(ProcessSort::Cpu),
        "MEM", sort_indicator(ProcessSort::Memory),
        "VIRT", "Threads",
    );
    frame.render_widget(
        Paragraph::new(Span::styled(hdr, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );

    // Auto-scroll to keep selection visible
    let max_visible = (inner.height as usize).saturating_sub(1);
    let sel = app.process_selected;
    let offset = if max_visible == 0 { 0 }
        else if sel < max_visible / 2 { 0 }
        else { sel.saturating_sub(max_visible / 2) };

    let w = inner.width as usize;
    for (row_idx, (i, p)) in app.processes.iter().enumerate()
        .skip(offset).take(max_visible).enumerate()
    {
        let y = inner.y + 1 + row_idx as u16;
        let is_sel = i == sel;
        let cpu_color = if p.cpu_percent > 80.0 { Color::Red }
            else if p.cpu_percent > 40.0 { Color::Yellow }
            else { Color::White };

        let line = format!(
            "{:>7} {:<20} {:>5} {:>7.1} {:>8} {:>8} {:>7}",
            p.pid, p.name, p.state, p.cpu_percent,
            common::format_kb(p.rss), common::format_kb(p.vsize), p.threads,
        );
        let padded = format!("{:<width$}", line, width = w);

        let style = if is_sel {
            Style::default().bg(Color::Rgb(40, 40, 80)).fg(Color::White).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(cpu_color)
        };
        frame.render_widget(
            Paragraph::new(Span::styled(padded, style)),
            Rect::new(inner.x, y, inner.width, 1),
        );
    }

}

fn render_status(frame: &mut Frame, app: &App, area: Rect) {
    let sort_name = match app.process_sort {
        ProcessSort::Cpu => "CPU%",
        ProcessSort::Memory => "MEM",
        ProcessSort::Pid => "PID",
    };
    let status = Paragraph::new(Line::from(vec![
        Span::styled(" q", Style::default().fg(Color::Yellow)),
        Span::raw(":quit  "),
        Span::styled("s", Style::default().fg(Color::Yellow)),
        Span::raw(format!(":sort({sort_name})  ")),
        Span::styled("/", Style::default().fg(Color::Yellow)),
        Span::raw(":filter  "),
        Span::styled("↑↓", Style::default().fg(Color::Yellow)),
        Span::raw(":select"),
    ]))
    .style(Style::default().bg(Color::DarkGray));
    frame.render_widget(status, area);
}
