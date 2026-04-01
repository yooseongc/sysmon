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

    let header = Row::new(vec![
        Cell::from(format!("PID{}", sort_indicator(ProcessSort::Pid))),
        Cell::from("Name"),
        Cell::from("State"),
        Cell::from(format!("CPU%{}", sort_indicator(ProcessSort::Cpu))),
        Cell::from(format!("MEM{}", sort_indicator(ProcessSort::Memory))),
        Cell::from("VIRT"),
        Cell::from("Threads"),
    ])
    .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = app
        .processes
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let style = if i == app.process_selected {
                Style::default().bg(Color::DarkGray).add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            let cpu_color = if p.cpu_percent > 80.0 {
                Color::Red
            } else if p.cpu_percent > 40.0 {
                Color::Yellow
            } else {
                Color::White
            };
            Row::new(vec![
                Cell::from(format!("{}", p.pid)),
                Cell::from(p.name.clone()),
                Cell::from(format!("{}", p.state)),
                Cell::from(format!("{:.1}", p.cpu_percent))
                    .style(Style::default().fg(cpu_color)),
                Cell::from(common::format_kb(p.rss)),
                Cell::from(common::format_kb(p.vsize)),
                Cell::from(format!("{}", p.threads)),
            ])
            .style(style)
        })
        .collect();

    let table = Table::new(
        rows,
        [
            Constraint::Length(8),
            Constraint::Min(20),
            Constraint::Length(6),
            Constraint::Length(8),
            Constraint::Length(10),
            Constraint::Length(10),
            Constraint::Length(8),
        ],
    )
    .header(header)
    .block(Block::default().borders(Borders::ALL).title("Processes"));

    frame.render_widget(table, area);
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
