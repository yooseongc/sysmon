use ratatui::prelude::*;
use ratatui::widgets::*;

use crate::app::{App, EventType, SystemTab};
use crate::collector::kernel_log::LogLevel;
use super::common;

pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .split(area);

    render_tabs(frame, app, chunks[0]);
    render_tab_content(frame, app, chunks[1]);
    render_status_bar(frame, app, chunks[2]);
}

fn render_tabs(frame: &mut Frame, app: &App, area: Rect) {
    let titles: Vec<Line> = SystemTab::ALL
        .iter()
        .map(|t| {
            let has_alert = app.has_alert_for_tab(*t);
            let is_active = *t == app.current_tab;
            let style = if has_alert {
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)
            } else if is_active {
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            let alert_marker = if has_alert { " !" } else { "" };
            Line::from(format!(" {} [{}]{} ", t.title(), t.index() + 1, alert_marker)).style(style)
        })
        .collect();
    let tabs = Tabs::new(titles)
        .block(Block::default().borders(Borders::ALL).title(" sysmon "))
        .select(app.current_tab.index())
        .highlight_style(Style::default().fg(Color::Yellow));
    frame.render_widget(tabs, area);
}

fn render_tab_content(frame: &mut Frame, app: &App, area: Rect) {
    match app.current_tab {
        SystemTab::Cpu => render_cpu(frame, app, area),
        SystemTab::Memory => render_memory(frame, app, area),
        SystemTab::Disk => render_disk(frame, app, area),
        SystemTab::Network => render_network(frame, app, area),
        SystemTab::Connections => render_connections(frame, app, area),
        SystemTab::Interrupts => render_interrupts(frame, app, area),
        SystemTab::KernelLog => render_kernel_log(frame, app, area),
    }
}

// ── CPU ──────────────────────────────────────────────────────────────

fn render_cpu(frame: &mut Frame, app: &App, area: Rect) {
    let cores_height = if app.cpu_show_threads {
        let num_cores = app.cpu_data.cores.len();
        let core_rows = (num_cores + 1) / 2;
        (core_rows as u16).max(1) + 2
    } else {
        3 // collapsed: single total bar
    };

    // Process events line height
    let events_height = if app.process_events.is_empty() { 0 } else { 2 };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(cores_height),
            Constraint::Length(5),  // summary + load
            Constraint::Length(events_height), // process events
            Constraint::Length(8),  // sparkline
            Constraint::Min(0),    // top processes
        ])
        .split(area);

    if app.cpu_show_threads {
        render_cpu_cores(frame, app, chunks[0]);
    } else {
        render_cpu_collapsed(frame, app, chunks[0]);
    }
    render_cpu_summary(frame, app, chunks[1]);
    if events_height > 0 {
        render_process_events(frame, app, chunks[2]);
    }
    render_sparkline_chart(
        frame, chunks[3],
        "CPU Usage (5 min)",
        &app.cpu_history.first().cloned().unwrap_or_default(),
        Color::Cyan, 100.0,
    );
    if app.cpu_show_tree {
        render_proc_tree(frame, app, chunks[4], &app.cpu_top_procs, "Process Tree (T:flat view)");
    } else {
        render_proc_table(
            frame, app, chunks[4],
            &app.cpu_top_procs,
            "Top Processes by CPU",
            true,
        );
    }
}

fn htop_cpu_bar(bd: &crate::collector::cpu::CpuBreakdown, bar_width: usize) -> Vec<Span<'static>> {
    let segments: &[(f64, Color, &str)] = &[
        (bd.user, Color::Green, "|"),
        (bd.nice, Color::Cyan, "|"),
        (bd.system, Color::Red, "|"),
        (bd.irq, Color::Magenta, "|"),
        (bd.softirq, Color::Magenta, "|"),
        (bd.steal, Color::White, "|"),
        (bd.iowait, Color::Yellow, "|"),
    ];
    let mut spans = Vec::new();
    let mut filled = 0usize;
    for &(pct, color, ch) in segments {
        let w = (pct / 100.0 * bar_width as f64).round() as usize;
        if w > 0 && filled + w <= bar_width {
            spans.push(Span::styled(ch.repeat(w), Style::default().fg(color)));
            filled += w;
        }
    }
    if filled < bar_width {
        spans.push(Span::raw(" ".repeat(bar_width - filled)));
    }
    spans
}

fn render_cpu_collapsed(frame: &mut Frame, app: &App, area: Rect) {
    let bd = &app.cpu_data.breakdown;
    let block = Block::default().borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height == 0 { return; }
    // Legend on border
    let legend = Line::from(vec![
        Span::raw(format!(" CPU [{} cores, t:expand]  ", app.cpu_data.cores.len())),
        Span::styled("■", Style::default().fg(Color::Green)), Span::raw("usr "),
        Span::styled("■", Style::default().fg(Color::Red)), Span::raw("sys "),
        Span::styled("■", Style::default().fg(Color::Magenta)), Span::raw("irq "),
        Span::styled("■", Style::default().fg(Color::Yellow)), Span::raw("iow "),
    ]);
    frame.render_widget(
        Paragraph::new(legend),
        Rect::new(area.x.saturating_add(1), area.y, area.width.saturating_sub(2), 1),
    );

    // Single total bar
    let bw = (inner.width as usize).saturating_sub(12);
    let mut spans = vec![Span::raw(" Total [")];
    spans.extend(htop_cpu_bar(bd, bw));
    spans.push(Span::raw(format!("{:5.1}%]", app.cpu_data.total_usage)));
    frame.render_widget(
        Paragraph::new(Line::from(spans)),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
}

fn render_cpu_cores(frame: &mut Frame, app: &App, area: Rect) {
    if app.cpu_data.cores.is_empty() {
        let p = Paragraph::new(" Collecting data...")
            .block(Block::default().borders(Borders::ALL).title("CPU"));
        frame.render_widget(p, area);
        return;
    }
    let num_cores = app.cpu_data.cores.len();
    let core_rows = (num_cores + 1) / 2;

    let block = Block::default().borders(Borders::ALL);
    let inner_area = block.inner(area);
    frame.render_widget(block, area);

    // Render colored legend on the title line area (first row of inner)
    if inner_area.height == 0 { return; }
    let legend = Line::from(vec![
        Span::raw(format!(" CPU [{} cores]  ", num_cores)),
        Span::styled("■", Style::default().fg(Color::Green)),
        Span::raw("low "),
        Span::styled("■", Style::default().fg(Color::Cyan)),
        Span::raw("nice "),
        Span::styled("■", Style::default().fg(Color::Red)),
        Span::raw("sys "),
        Span::styled("■", Style::default().fg(Color::Magenta)),
        Span::raw("irq "),
        Span::styled("■", Style::default().fg(Color::Yellow)),
        Span::raw("iow "),
        Span::styled("■", Style::default().fg(Color::White)),
        Span::raw("stl"),
    ]);
    // Render legend at top-left of the block's border area (y = area.y, x = area.x + 1)
    frame.render_widget(
        Paragraph::new(legend),
        Rect::new(area.x.saturating_add(1), area.y, area.width.saturating_sub(2), 1),
    );

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(inner_area);

    let bar_width = |col: Rect| -> usize { (col.width as usize).saturating_sub(20) };

    for (i, core) in app.cpu_data.cores.iter().enumerate() {
        let col_idx = if i < core_rows { 0 } else { 1 };
        let row_idx = if i < core_rows { i } else { i - core_rows };
        let Some(col_area) = cols.get(col_idx) else { continue };
        if row_idx as u16 >= col_area.height { continue; }

        let mut spans = vec![
            Span::styled(format!("{:>5} ", format!("cpu{}", core.id)), Style::default().fg(Color::DarkGray)),
            Span::raw("["),
        ];
        spans.extend(htop_cpu_bar(&core.breakdown, bar_width(*col_area)));
        spans.push(Span::raw(format!("{:5.1}%]", core.usage)));
        frame.render_widget(
            Paragraph::new(Line::from(spans)),
            Rect::new(col_area.x, col_area.y + row_idx as u16, col_area.width, 1),
        );
    }
}

fn render_cpu_summary(frame: &mut Frame, app: &App, area: Rect) {
    let bd = &app.cpu_data.breakdown;
    let cd = &app.cpu_data;

    // Threshold coloring for total usage
    let total_style = if cd.total_usage > 90.0 {
        Style::default().fg(Color::White).bg(Color::Red).add_modifier(Modifier::BOLD)
    } else {
        Style::default()
    };

    let lines = vec![
        Line::from(vec![
            Span::styled("  usr ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            Span::raw(format!("{:5.1}%", bd.user + bd.nice)),
            Span::raw("  "),
            Span::styled("sys ", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
            Span::raw(format!("{:5.1}%", bd.system)),
            Span::raw("  "),
            Span::styled("irq ", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
            Span::raw(format!("{:5.1}%", bd.irq + bd.softirq)),
            Span::raw("  "),
            Span::styled("iow ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(format!("{:5.1}%", bd.iowait)),
            Span::raw("  "),
            Span::styled("stl ", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::raw(format!("{:5.1}%", bd.steal)),
            Span::raw("  "),
            Span::styled("idl ", Style::default().fg(Color::DarkGray).add_modifier(Modifier::BOLD)),
            Span::raw(format!("{:5.1}%", bd.idle)),
            Span::raw("  "),
            Span::styled(format!("TOTAL {:.1}%", cd.total_usage), total_style),
        ]),
        Line::from(vec![
            Span::styled("  Load: ", Style::default().fg(Color::Cyan)),
            Span::raw(format!("{:.2} {:.2} {:.2}", cd.load_avg_1, cd.load_avg_5, cd.load_avg_15)),
            Span::raw("    "),
            Span::styled("RunQ: ", Style::default().fg(Color::Green)),
            Span::raw(format!("{}", cd.procs_running)),
            Span::raw("  "),
            Span::styled("Blocked: ", Style::default().fg(Color::Red)),
            Span::raw(format!("{}", cd.procs_blocked)),
            Span::raw("    "),
            Span::styled("CS/s: ", Style::default().fg(Color::Yellow)),
            Span::raw(format!("{:.0}", cd.context_switches_per_sec)),
        ]),
    ];
    let widget = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL).title("Summary"));
    frame.render_widget(widget, area);
}

fn render_process_events(frame: &mut Frame, app: &App, area: Rect) {
    if area.height == 0 { return; }

    let mut spans: Vec<Span> = vec![Span::styled("  Events: ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))];

    // Show most recent events (up to what fits)
    let recent: Vec<_> = app.process_events.iter().rev().take(10).collect();
    for ev in &recent {
        let (marker, color) = if ev.event_type == EventType::Born {
            ("[+]", Color::Green)
        } else {
            ("[-]", Color::Red)
        };
        spans.push(Span::styled(
            format!("{}{}({}) {}s ago  ", marker, ev.name, ev.pid, ev.age_secs),
            Style::default().fg(color),
        ));
    }

    let line = Line::from(spans);
    let widget = Paragraph::new(vec![line])
        .block(Block::default().borders(Borders::ALL).title("Process Events"));
    frame.render_widget(widget, area);
}

// ── Memory ───────────────────────────────────────────────────────────

fn render_memory(frame: &mut Frame, app: &App, area: Rect) {
    let has_slabs = !app.top_slabs.is_empty();
    let breakdown_height: u16 = 4 + if has_slabs { 6 } else { 0 }; // base 4 lines + slab lines

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // memory gauge
            Constraint::Length(3), // swap gauge
            Constraint::Length(breakdown_height), // memory breakdown
            Constraint::Length(8), // sparkline
            Constraint::Min(0),   // top processes
        ])
        .split(area);

    // Memory gauge with threshold coloring
    let mem_label = format!(
        "{} / {} ({:.1}%)",
        common::format_kb(app.memory_data.used_kb),
        common::format_kb(app.memory_data.total_kb),
        app.memory_data.used_percent,
    );
    let gauge_color = if app.memory_data.used_percent > 90.0 { Color::Red }
        else if app.memory_data.used_percent > 70.0 { Color::Yellow }
        else { Color::Cyan };
    let mem_gauge = Gauge::default()
        .block(Block::default().title("Memory").borders(Borders::ALL))
        .gauge_style(Style::default().fg(gauge_color).bg(Color::DarkGray))
        .percent(app.memory_data.used_percent.clamp(0.0, 100.0) as u16)
        .label(mem_label);
    frame.render_widget(mem_gauge, chunks[0]);

    // Swap gauge
    let swap_label = format!(
        "{} / {} ({:.1}%)",
        common::format_kb(app.memory_data.swap_used_kb),
        common::format_kb(app.memory_data.swap_total_kb),
        app.memory_data.swap_used_percent,
    );
    let swap_gauge = Gauge::default()
        .block(Block::default().title("Swap").borders(Borders::ALL))
        .gauge_style(Style::default().fg(Color::Yellow).bg(Color::DarkGray))
        .percent(app.memory_data.swap_used_percent.clamp(0.0, 100.0) as u16)
        .label(swap_label);
    frame.render_widget(swap_gauge, chunks[1]);

    // Memory breakdown
    render_memory_breakdown(frame, app, chunks[2]);

    // Sparkline
    render_sparkline_chart(
        frame, chunks[3],
        "Memory Usage (5 min)",
        &app.memory_history,
        Color::Cyan, 100.0,
    );

    // Top processes by memory
    render_proc_table(
        frame, app, chunks[4],
        &app.mem_top_procs,
        "Top Processes by Memory",
        false,
    );
}

fn render_memory_breakdown(frame: &mut Frame, app: &App, area: Rect) {
    let m = &app.memory_data;
    // Compute app memory = used - buffers - cached - slab
    let app_kb = m.used_kb.saturating_sub(m.buffers_kb + m.cached_kb + m.slab_kb);

    let mut lines = vec![
        Line::from(vec![
            Span::styled("  Used: ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(format!(
                "{} = App {} + Buffers {} + Cached {} + Slab {}",
                common::format_kb(m.used_kb),
                common::format_kb(app_kb),
                common::format_kb(m.buffers_kb),
                common::format_kb(m.cached_kb),
                common::format_kb(m.slab_kb),
            )),
        ]),
        Line::from(vec![
            Span::styled("  Slab: ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(format!(
                "{} (reclaimable {} + unreclaimable {})",
                common::format_kb(m.slab_kb),
                common::format_kb(m.sreclaimable_kb),
                common::format_kb(m.sunreclaim_kb),
            )),
        ]),
        Line::from(vec![
            Span::styled("  Page Cache: ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(format!(
                "active {} + inactive {}",
                common::format_kb(m.active_file_kb),
                common::format_kb(m.inactive_file_kb),
            )),
        ]),
    ];

    // Top slabs
    if !app.top_slabs.is_empty() {
        lines.push(Line::from(Span::styled(
            "  Top Slabs:",
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )));
        for slab in app.top_slabs.iter().take(5) {
            lines.push(Line::from(format!(
                "    {:<30} {}",
                slab.name,
                common::format_bytes(slab.used_bytes as f64),
            )));
        }
    }

    let widget = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL).title("Memory Breakdown"));
    frame.render_widget(widget, area);
}

// ── Disk I/O ─────────────────────────────────────────────────────────

fn render_disk(frame: &mut Frame, app: &App, area: Rect) {
    let num_disks = app.disk_history.len().min(6);
    let disk_box_height: u16 = 8;

    // Responsive columns
    let num_cols = if area.width >= 160 { 3 } else if area.width >= 80 { 2 } else { 1 };
    let disk_rows = (num_disks + num_cols - 1) / num_cols;
    let sparkline_height = if disk_rows > 0 { (disk_rows as u16) * disk_box_height } else { 0 };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(8),                       // table
            Constraint::Length(sparkline_height),      // sparklines
        ])
        .split(area);

    // Table
    let header = Row::new(vec![
        Cell::from("Device"), Cell::from("Read IOPS"), Cell::from("Write IOPS"),
        Cell::from("Read/s"), Cell::from("Write/s"), Cell::from("IO Queue"), Cell::from("%util"),
    ]).style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = app.disk_data.iter().map(|d| {
        let util_color = if d.io_util_percent > 90.0 { Color::Red }
            else if d.io_util_percent > 50.0 { Color::Yellow }
            else { Color::Green };
        Row::new(vec![
            Cell::from(d.name.clone()),
            Cell::from(format!("{:.0}", d.read_iops)),
            Cell::from(format!("{:.0}", d.write_iops)),
            Cell::from(common::format_bytes(d.read_bytes_per_sec)),
            Cell::from(common::format_bytes(d.write_bytes_per_sec)),
            Cell::from(format!("{}", d.io_in_progress)),
            Cell::from(format!("{:.1}%", d.io_util_percent)).style(Style::default().fg(util_color)),
        ])
    }).collect();

    let table = Table::new(rows, [
        Constraint::Length(12), Constraint::Length(12), Constraint::Length(12),
        Constraint::Length(12), Constraint::Length(12), Constraint::Length(10), Constraint::Length(10),
    ]).header(header)
    .block(Block::default().borders(Borders::ALL).title("Disk I/O"));
    frame.render_widget(table, chunks[0]);

    // Responsive box charts per disk device
    if sparkline_height > 0 {
        let row_areas = Layout::default()
            .direction(Direction::Vertical)
            .constraints((0..disk_rows).map(|_| Constraint::Length(disk_box_height)).collect::<Vec<_>>())
            .split(chunks[1]);

        let col_constraints: Vec<Constraint> = (0..num_cols)
            .map(|_| Constraint::Ratio(1, num_cols as u32))
            .collect();

        for (i, (name, read_hist, write_hist)) in app.disk_history.iter().take(num_disks).enumerate() {
            let row = i / num_cols;
            let col = i % num_cols;
            let Some(row_area) = row_areas.get(row) else { continue };
            let col_areas = Layout::default()
                .direction(Direction::Horizontal)
                .constraints(col_constraints.clone())
                .split(*row_area);
            let Some(cell) = col_areas.get(col) else { continue };

            render_rxtx_box(frame, *cell, name, read_hist, write_hist);
        }
    }
}

// ── Network ──────────────────────────────────────────────────────────

fn render_network(frame: &mut Frame, app: &App, area: Rect) {
    // If overlay is active, render it on top
    if app.net_show_overlay {
        if let Some(stats) = &app.net_iface_stats {
            render_net_overlay(frame, stats, area);
            return;
        }
    }

    let ss = &app.socket_summary;
    let has_conntrack = app.conntrack.max > 0;
    let has_nfqueue = !app.nfqueue.is_empty();
    let info_height = 5 + if has_conntrack { 1 } else { 0 } + app.nfqueue.len().min(10) as u16;
    let num_ifaces = app.network_history.len().min(8);
    let iface_box_height: u16 = 8;

    // Responsive columns
    let num_cols = if area.width >= 160 { 3 } else if area.width >= 80 { 2 } else { 1 };
    let graph_rows = (num_ifaces + num_cols - 1) / num_cols;
    let graph_height = if graph_rows > 0 { (graph_rows as u16) * iface_box_height } else { 0 };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(info_height), // socket summary + netfilter
            Constraint::Min(6),             // table
            Constraint::Length(graph_height), // nload-style graphs
        ])
        .split(area);

    // Socket summary + netfilter info
    {
        let mut lines = vec![
            Line::from(vec![
                Span::styled("  TCP: ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw(format!(
                    "inuse {} orphan {} tw {} alloc {} mem {}p",
                    ss.tcp_inuse, ss.tcp_orphan, ss.tcp_tw, ss.tcp_alloc, ss.tcp_mem_pages
                )),
            ]),
            Line::from(vec![
                Span::styled("  UDP: ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw(format!("inuse {} mem {}p", ss.udp_inuse, ss.udp_mem_pages)),
                Span::raw("    "),
                Span::styled("RAW: ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw(format!("inuse {}", ss.raw_inuse)),
                Span::raw("    "),
                Span::styled("FRAG: ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw(format!("inuse {} mem {}", ss.frag_inuse, ss.frag_memory)),
            ]),
        ];
        if has_conntrack {
            let pct = if app.conntrack.max > 0 {
                app.conntrack.count as f64 / app.conntrack.max as f64 * 100.0
            } else { 0.0 };
            let color = if pct > 80.0 { Color::Red } else if pct > 50.0 { Color::Yellow } else { Color::Green };
            lines.push(Line::from(vec![
                Span::styled("  Conntrack: ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::styled(format!("{} / {} ({:.1}%)", app.conntrack.count, app.conntrack.max, pct), Style::default().fg(color)),
            ]));
        }
        if has_nfqueue {
            for q in &app.nfqueue {
                lines.push(Line::from(vec![
                    Span::styled("  NFQueue ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                    Span::raw(format!("#{}: queued={} dropped={}", q.queue_num, q.queue_total, q.queue_dropped)),
                ]));
            }
        }
        let info = Paragraph::new(lines)
            .block(Block::default().borders(Borders::ALL).title("Sockets / Netfilter"));
        frame.render_widget(info, chunks[0]);
    }

    // Interface table with cursor and auto-scroll
    {
        let block = Block::default().borders(Borders::ALL).title("Interfaces (up/dn select, Enter: details)");
        let inner = block.inner(chunks[1]);
        frame.render_widget(block, chunks[1]);

        if inner.height > 0 && inner.width > 0 {
            let max_visible = (inner.height as usize).saturating_sub(1); // minus header
            let sel = app.net_selected_iface;
            // Auto-adjust offset so selection is visible
            let offset = if sel < app.net_table_offset {
                sel
            } else if sel >= app.net_table_offset + max_visible {
                sel.saturating_sub(max_visible - 1)
            } else {
                app.net_table_offset
            };

            // Header
            let hdr = "  Interface      RX/s         TX/s         RX pkt/s   TX pkt/s   RX Err  TX Err  RX Drop TX Drop";
            frame.render_widget(
                Paragraph::new(Span::styled(hdr, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))),
                Rect::new(inner.x, inner.y, inner.width, 1),
            );

            for (row_idx, (i, n)) in app.network_data.iter().enumerate()
                .skip(offset).take(max_visible).enumerate()
            {
                let y = inner.y + 1 + row_idx as u16;
                let is_sel = i == sel;
                let marker = if is_sel { ">" } else { " " };
                let line = format!(
                    "{} {:<13} {:>10} {:>10} {:>8.0} {:>8.0} {:>6} {:>6} {:>6} {:>6}",
                    marker, n.name,
                    common::format_bytes(n.rx_bytes_per_sec),
                    common::format_bytes(n.tx_bytes_per_sec),
                    n.rx_packets_per_sec, n.tx_packets_per_sec,
                    n.rx_errors, n.tx_errors, n.rx_drops, n.tx_drops,
                );
                let padded = format!("{:<width$}", line, width = inner.width as usize);
                let style = if is_sel {
                    Style::default().bg(Color::Rgb(40, 40, 80)).fg(Color::White).add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                frame.render_widget(
                    Paragraph::new(Span::styled(padded, style)),
                    Rect::new(inner.x, y, inner.width, 1),
                );
            }
        }
    }

    // Responsive box charts per interface
    if graph_height > 0 {
        let row_areas = Layout::default()
            .direction(Direction::Vertical)
            .constraints((0..graph_rows).map(|_| Constraint::Length(iface_box_height)).collect::<Vec<_>>())
            .split(chunks[2]);

        let col_constraints: Vec<Constraint> = (0..num_cols)
            .map(|_| Constraint::Ratio(1, num_cols as u32))
            .collect();

        for (i, (name, rx_hist, tx_hist)) in app.network_history.iter().take(num_ifaces).enumerate() {
            let row = i / num_cols;
            let col = i % num_cols;
            let Some(row_area) = row_areas.get(row) else { continue };
            let col_areas = Layout::default()
                .direction(Direction::Horizontal)
                .constraints(col_constraints.clone())
                .split(*row_area);
            let Some(cell) = col_areas.get(col) else { continue };

            render_rxtx_box(frame, *cell, name, rx_hist, tx_hist);
        }
    }
}

fn render_net_overlay(frame: &mut Frame, stats: &crate::collector::network::InterfaceStats, area: Rect) {
    let mut lines = vec![
        Line::from(vec![
            Span::styled("  Interface: ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(&stats.name),
            Span::raw("    "),
            Span::styled("Speed: ", Style::default().fg(Color::Cyan)),
            Span::raw(&stats.speed),
            Span::raw("    "),
            Span::styled("MTU: ", Style::default().fg(Color::Cyan)),
            Span::raw(format!("{}", stats.mtu)),
            Span::raw("    "),
            Span::styled("State: ", Style::default().fg(Color::Cyan)),
            Span::styled(
                &stats.operstate,
                if stats.operstate == "up" { Style::default().fg(Color::Green) }
                else { Style::default().fg(Color::Red) }
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "  Statistics (/sys/class/net/.../statistics/)",
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
    ];

    // Display stats in 2-column layout
    if !stats.stats.is_empty() {
        let half = (stats.stats.len() + 1) / 2;
        for i in 0..half {
            let mut spans = vec![];
            if let Some((k, v)) = stats.stats.get(i) {
                spans.push(Span::styled(format!("  {:<30}", k), Style::default().fg(Color::White)));
                spans.push(Span::styled(format!("{:>14}", v), Style::default().fg(Color::Cyan)));
            }
            if let Some((k2, v2)) = stats.stats.get(i + half) {
                spans.push(Span::raw("    "));
                spans.push(Span::styled(format!("{:<30}", k2), Style::default().fg(Color::White)));
                spans.push(Span::styled(format!("{:>14}", v2), Style::default().fg(Color::Cyan)));
            }
            lines.push(Line::from(spans));
        }
    }

    let paragraph = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL).title(format!(
            "{} — Interface Details (Enter: back)", stats.name
        )))
        .scroll((0, 0));
    frame.render_widget(paragraph, area);
}

// ── Connections ─────────────────────────────────────────────────────

fn render_connections(frame: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5), // state summary
            Constraint::Min(0),   // connection list
        ])
        .split(area);

    // State summary box
    {
        let s = &app.tcp_state_summary;
        let lines = vec![
            Line::from(vec![
                Span::styled("  ESTAB ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                Span::raw(format!("{:<6}", s.established)),
                Span::styled("  TIME_WAIT ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::raw(format!("{:<6}", s.time_wait)),
                Span::styled("  LISTEN ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw(format!("{:<6}", s.listen)),
                Span::styled("  CLOSE_WAIT ", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                Span::raw(format!("{:<6}", s.close_wait)),
                Span::styled("  SYN_SENT ", Style::default().fg(Color::Magenta)),
                Span::raw(format!("{:<4}", s.syn_sent)),
            ]),
            Line::from(vec![
                Span::styled("  Total: ", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Span::raw(format!("{}", s.total)),
                Span::raw("    "),
                Span::styled("FIN_WAIT1 ", Style::default().fg(Color::DarkGray)),
                Span::raw(format!("{} ", s.fin_wait1)),
                Span::styled("FIN_WAIT2 ", Style::default().fg(Color::DarkGray)),
                Span::raw(format!("{} ", s.fin_wait2)),
                Span::styled("CLOSING ", Style::default().fg(Color::DarkGray)),
                Span::raw(format!("{} ", s.closing)),
                Span::styled("LAST_ACK ", Style::default().fg(Color::DarkGray)),
                Span::raw(format!("{}", s.last_ack)),
            ]),
        ];
        let widget = Paragraph::new(lines)
            .block(Block::default().borders(Borders::ALL).title("TCP State Summary"));
        frame.render_widget(widget, chunks[0]);
    }

    // Connection list with filter, scroll, hscroll
    {
        let filter_style = if app.conn_filter_editing {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default().fg(Color::DarkGray)
        };

        // Filter connections
        let filtered: Vec<&crate::collector::tcp::TcpConnection> = app.tcp_connections.iter()
            .filter(|c| {
                if app.conn_filter.is_empty() { return true; }
                let f = app.conn_filter.to_lowercase();
                c.local_addr.to_lowercase().contains(&f)
                    || c.remote_addr.to_lowercase().contains(&f)
                    || c.state_name.to_lowercase().contains(&f)
                    || c.process_name.to_lowercase().contains(&f)
                    || c.pid.to_string().contains(&f)
            })
            .collect();

        let total = filtered.len();
        let scroll = app.conn_scroll.min(total.saturating_sub(1));

        // Filter bar + table split
        let inner_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(0)])
            .split(chunks[1]);

        let cursor = if app.conn_filter_editing { "|" } else { "" };
        let filter_line = if app.conn_filter.is_empty() && !app.conn_filter_editing {
            format!(" Connections ({total})  /:filter c:clear up/dn/PgUp/PgDn:scroll <->:hscroll")
        } else {
            format!(" Connections ({total})  /{}{cursor}", app.conn_filter)
        };
        frame.render_widget(Paragraph::new(filter_line).style(filter_style), inner_chunks[0]);

        let block = Block::default().borders(Borders::ALL).title(
            if total > 0 { format!(" [{}/{}] <->:hscroll", scroll + 1, total) } else { String::new() }
        );
        let inner = block.inner(inner_chunks[1]);
        frame.render_widget(block, inner_chunks[1]);

        if inner.height == 0 || inner.width == 0 { return; }

        // Header
        let hdr = "  Local                   Remote                  State        PID    Process";
        let w = inner.width as usize;
        let hoff = app.conn_hscroll;
        let hdr_disp: String = hdr.chars().skip(hoff).take(w).collect();
        frame.render_widget(
            Paragraph::new(Span::styled(hdr_disp, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))),
            Rect::new(inner.x, inner.y, inner.width, 1),
        );

        let max_rows = (inner.height as usize).saturating_sub(1);
        for (row_idx, conn) in filtered.iter().skip(scroll).take(max_rows).enumerate() {
            let y = inner.y + 1 + row_idx as u16;
            let is_cursor = row_idx == 0;

            let state_color = match conn.state_name {
                "ESTABLISHED" => Color::Green,
                "LISTEN" => Color::Cyan,
                "TIME_WAIT" => Color::Yellow,
                "CLOSE_WAIT" => Color::Red,
                "SYN_SENT" | "SYN_RECV" => Color::Magenta,
                _ => Color::DarkGray,
            };

            let pid_str = if conn.pid > 0 { format!("{}", conn.pid) } else { "-".to_string() };
            let line_str = format!(
                "{:>22}  {:>22}  {:<12} {:>6} {}",
                conn.local_addr, conn.remote_addr, conn.state_name,
                pid_str, conn.process_name,
            );

            let display: String = line_str.chars().skip(hoff).take(w).collect();
            let padded = format!("{:<width$}", display, width = w);

            let style = if is_cursor {
                Style::default().bg(Color::Rgb(40, 40, 80)).fg(Color::White).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(state_color)
            };

            frame.render_widget(
                Paragraph::new(Span::styled(padded, style)),
                Rect::new(inner.x, y, inner.width, 1),
            );
        }
    }
}

// ── Interrupts ───────────────────────────────────────────────────────

fn render_interrupts(frame: &mut Frame, app: &App, area: Rect) {
    if app.interrupt_data.is_empty() {
        let p = Paragraph::new(" Collecting data...")
            .block(Block::default().borders(Borders::ALL).title("Interrupts"));
        frame.render_widget(p, area);
        return;
    }

    // Responsive: show as many CPU columns as fit
    let show_cpus = (area.width as usize / 8).min(app.interrupt_num_cpus);

    // Filter IRQs
    let filtered: Vec<&crate::collector::interrupts::InterruptData> = app.interrupt_data.iter()
        .filter(|irq| {
            if app.irq_filter.is_empty() { return true; }
            let f = app.irq_filter.to_lowercase();
            irq.irq.to_lowercase().contains(&f) || irq.device.to_lowercase().contains(&f)
        })
        .collect();
    let total = filtered.len();
    let scroll = app.irq_scroll.min(total.saturating_sub(1));

    // Split: filter bar + table
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(area);

    // Filter bar
    let filter_style = if app.irq_filter_editing { Style::default().fg(Color::Yellow) } else { Style::default().fg(Color::DarkGray) };
    let cursor = if app.irq_filter_editing { "|" } else { "" };
    let filter_line = if app.irq_filter.is_empty() && !app.irq_filter_editing {
        format!(" Interrupts ({total} IRQs, {} CPUs)  /:filter c:clear up/dn PgUp/Dn:scroll", app.interrupt_num_cpus)
    } else {
        format!(" Interrupts ({total} IRQs)  /{}{cursor}", app.irq_filter)
    };
    frame.render_widget(Paragraph::new(filter_line).style(filter_style), chunks[0]);

    // Manually render with cursor + hscroll
    let block = Block::default().borders(Borders::ALL).title(
        if total > 0 { format!(" [{}/{}] <->:hscroll", scroll + 1, total) } else { String::new() }
    );
    let inner = block.inner(chunks[1]);
    frame.render_widget(block, chunks[1]);

    if inner.height == 0 || inner.width == 0 { return; }

    // Build header string
    let mut hdr = format!("{:>6} {:>8}", "IRQ", "Total/s");
    for i in 0..show_cpus { hdr.push_str(&format!(" {:>6}", format!("CPU{}", i))); }
    hdr.push_str("  Device");

    let w = inner.width as usize;
    let hoff = app.irq_hscroll;
    let hdr_disp: String = hdr.chars().skip(hoff).take(w).collect();
    frame.render_widget(
        Paragraph::new(Span::styled(hdr_disp, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );

    let max_rows = (inner.height as usize).saturating_sub(1);
    for (row_idx, irq) in filtered.iter().skip(scroll).take(max_rows).enumerate() {
        let y = inner.y + 1 + row_idx as u16;
        let is_cursor = row_idx == 0;

        let mut line = format!("{:>6} {:>8.0}", irq.irq, irq.total_per_sec);
        for i in 0..show_cpus {
            let v = irq.per_cpu_per_sec.get(i).copied().unwrap_or(0.0);
            line.push_str(&format!(" {:>6.0}", v));
        }
        line.push_str(&format!("  {}", irq.device));

        let display: String = line.chars().skip(hoff).take(w).collect();
        let padded = format!("{:<width$}", display, width = w);

        let style = if is_cursor {
            Style::default().bg(Color::Rgb(40, 40, 80)).fg(Color::White).add_modifier(Modifier::BOLD)
        } else if irq.total_per_sec > 10000.0 {
            Style::default().fg(Color::Red)
        } else if irq.total_per_sec > 1000.0 {
            Style::default().fg(Color::Yellow)
        } else if irq.total_per_sec > 0.0 {
            Style::default().fg(Color::Green)
        } else {
            Style::default().fg(Color::DarkGray)
        };

        frame.render_widget(
            Paragraph::new(Span::styled(padded, style)),
            Rect::new(inner.x, y, inner.width, 1),
        );
    }
}

// ── Kernel Log ───────────────────────────────────────────────────────

fn render_kernel_log(frame: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(0)])
        .split(area);

    let filter_style = if app.kernel_log_filter_editing {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default()
    };
    let cursor = if app.kernel_log_filter_editing { "|" } else { "" };
    let filter_text = if app.kernel_log_filter.is_empty() && !app.kernel_log_filter_editing {
        String::from(" (press / to filter, l to change level, c to clear)")
    } else {
        format!(" /{}{}", app.kernel_log_filter, cursor)
    };
    let filter_bar = Paragraph::new(Line::from(vec![
        Span::styled(
            format!(" Level>={} ", app.kernel_log_min_level.label()),
            Style::default().fg(Color::Black).bg(Color::Yellow),
        ),
        Span::styled(filter_text, filter_style),
    ])).block(Block::default().borders(Borders::ALL).title("Filter").border_style(filter_style));
    frame.render_widget(filter_bar, chunks[0]);

    let filtered = app.filtered_kernel_logs();
    let lines: Vec<Line> = filtered.iter().map(|entry| {
        let level_color = match entry.level {
            LogLevel::Emergency | LogLevel::Alert | LogLevel::Critical => Color::Red,
            LogLevel::Error => Color::LightRed,
            LogLevel::Warning => Color::Yellow,
            LogLevel::Notice => Color::Cyan,
            LogLevel::Info => Color::White,
            LogLevel::Debug => Color::DarkGray,
        };
        let mut spans = vec![
            Span::styled(format!("{:>6} ", entry.level.label()), Style::default().fg(level_color).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{} ", entry.timestamp), Style::default().fg(Color::DarkGray)),
        ];
        if !entry.service.is_empty() {
            spans.push(Span::styled(format!("{}: ", entry.service), Style::default().fg(Color::Green)));
        }
        spans.push(Span::raw(entry.message.clone()));
        Line::from(spans)
    }).collect();

    let title = format!("Kernel Log ({} entries)", filtered.len());
    let paragraph = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL).title(title))
        .scroll((app.kernel_log_scroll, 0));
    frame.render_widget(paragraph, chunks[1]);
}

// ── Shared helpers ───────────────────────────────────────────────────

fn render_sparkline_chart(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    data: &[f64],
    color: Color,
    max_val: f64,
) {
    let safe_max = if max_val > 0.0 { max_val } else { 1.0 };
    let scaled: Vec<u64> = data.iter().map(|v| (v / safe_max * 100.0).clamp(0.0, 100.0) as u64).collect();
    let current = data.last().copied().unwrap_or(0.0);
    let spark = Sparkline::default()
        .block(Block::default().borders(Borders::ALL).title(format!(
            "{} — {:.1}%", title, current
        )))
        .data(&scaled)
        .max(100)
        .style(Style::default().fg(color));
    frame.render_widget(spark, area);
}

fn render_proc_table(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    procs: &[crate::collector::process::ProcessData],
    title: &str,
    show_cpu_highlight: bool,
) {
    // Filter
    let filtered: Vec<&crate::collector::process::ProcessData> = procs.iter()
        .filter(|p| {
            if app.hide_kernel_procs && p.vsize == 0 { return false; }
            if app.sys_proc_filter.is_empty() { return true; }
            let f = app.sys_proc_filter.to_lowercase();
            p.name.to_lowercase().contains(&f) || p.pid.to_string().contains(&f)
        })
        .collect();

    let total = filtered.len();
    let scroll = app.proc_table_scroll.min(total.saturating_sub(1));

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(area);

    // Filter bar
    let filter_style = if app.sys_proc_filter_editing {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let cursor = if app.sys_proc_filter_editing { "|" } else { "" };
    let kernel_label = if app.hide_kernel_procs { " [K:hidden]" } else { "" };
    let tree_label = if show_cpu_highlight { " T:tree" } else { "" };
    let filter_line = if app.sys_proc_filter.is_empty() && !app.sys_proc_filter_editing {
        format!(" {title} ({total}){kernel_label}  /:filter k:kernel t:threads{tree_label} <->:hscroll")
    } else {
        format!(" {title} ({total}){kernel_label}  /{}{cursor}", app.sys_proc_filter)
    };
    frame.render_widget(Paragraph::new(filter_line).style(filter_style), chunks[0]);

    // Build lines manually for htop cursor + hscroll
    let block = Block::default().borders(Borders::ALL).title(
        if total > 0 { format!(" [{}/{}]", scroll + 1, total) } else { String::new() }
    );
    let inner = block.inner(chunks[1]);
    frame.render_widget(block, chunks[1]);

    if inner.height == 0 || inner.width == 0 { return; }

    // Header line — now includes SWAP column
    let header_str = "  PID  UID S  CPU%      MEM   SWAP     VIRT THR minF/s majF/s  VMA COMMAND";
    let hoff = app.proc_table_hscroll;
    let w = inner.width as usize;
    let hdr_display: String = header_str.chars().skip(hoff).take(w).collect();
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(hdr_display, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );

    // Data rows
    let max_rows = (inner.height as usize).saturating_sub(1);
    for (row_idx, p) in filtered.iter().skip(scroll).take(max_rows).enumerate() {
        let y = inner.y + 1 + row_idx as u16;
        let is_cursor = row_idx == 0; // cursor is always at scroll position (top visible row)

        let display_name = if !p.cmdline.is_empty() { &p.cmdline } else { &p.name };
        let line_str = format!(
            "{:>5} {:>4} {} {:5.1} {:>8} {:>6} {:>8} {:>3} {:>6.0} {:>6.0} {:>4} {}",
            p.pid, p.uid, p.state, p.cpu_percent,
            common::format_kb(p.rss),
            if p.swap_kb > 0 { common::format_kb(p.swap_kb) } else { "-".to_string() },
            common::format_kb(p.vsize),
            p.threads, p.minflt_per_sec, p.majflt_per_sec, p.vma_count,
            display_name,
        );

        let display: String = line_str.chars().skip(hoff).take(w).collect();
        // Pad to full width for cursor highlight
        let padded = format!("{:<width$}", display, width = w);

        let style = if is_cursor {
            Style::default().bg(Color::Rgb(40, 40, 80)).fg(Color::White).add_modifier(Modifier::BOLD)
        } else {
            let val_color = if show_cpu_highlight {
                if p.cpu_percent > 80.0 { Color::Red }
                else if p.cpu_percent > 40.0 { Color::Yellow }
                else if p.cpu_percent > 0.1 { Color::Green }
                else { Color::DarkGray }
            } else if p.rss > 1_048_576 { Color::Red }
            else if p.rss > 524_288 { Color::Yellow }
            else { Color::White };
            Style::default().fg(val_color)
        };

        frame.render_widget(
            Paragraph::new(Span::styled(padded, style)),
            Rect::new(inner.x, y, inner.width, 1),
        );
    }
}

/// Render processes in tree form based on ppid hierarchy
fn render_proc_tree(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    procs: &[crate::collector::process::ProcessData],
    title: &str,
) {
    // Build parent -> children map
    let mut children_map: std::collections::HashMap<u32, Vec<&crate::collector::process::ProcessData>> =
        std::collections::HashMap::new();
    let pid_set: std::collections::HashSet<u32> = procs.iter().map(|p| p.pid).collect();

    for p in procs {
        let parent = if pid_set.contains(&p.ppid) { p.ppid } else { 0 };
        children_map.entry(parent).or_default().push(p);
    }

    // Sort children by CPU desc within each parent
    for children in children_map.values_mut() {
        children.sort_by(|a, b| {
            b.cpu_percent.partial_cmp(&a.cpu_percent).unwrap_or(std::cmp::Ordering::Equal)
        });
    }

    // DFS to build flat list with indentation
    let mut tree_lines: Vec<(usize, &crate::collector::process::ProcessData)> = Vec::new();

    fn dfs<'a>(
        pid: u32,
        depth: usize,
        children_map: &std::collections::HashMap<u32, Vec<&'a crate::collector::process::ProcessData>>,
        tree_lines: &mut Vec<(usize, &'a crate::collector::process::ProcessData)>,
    ) {
        if let Some(children) = children_map.get(&pid) {
            for child in children {
                tree_lines.push((depth, child));
                dfs(child.pid, depth + 1, children_map, tree_lines);
            }
        }
    }

    // Start from roots (parent=0 or parent not in set)
    dfs(0, 0, &children_map, &mut tree_lines);

    // Filter
    let filtered: Vec<(usize, &crate::collector::process::ProcessData)> = tree_lines.into_iter()
        .filter(|(_, p)| {
            if app.hide_kernel_procs && p.vsize == 0 { return false; }
            if app.sys_proc_filter.is_empty() { return true; }
            let f = app.sys_proc_filter.to_lowercase();
            p.name.to_lowercase().contains(&f) || p.pid.to_string().contains(&f)
        })
        .collect();

    let total = filtered.len();
    let scroll = app.proc_table_scroll.min(total.saturating_sub(1));

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(area);

    // Filter bar
    let filter_style = if app.sys_proc_filter_editing {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let cursor = if app.sys_proc_filter_editing { "|" } else { "" };
    let kernel_label = if app.hide_kernel_procs { " [K:hidden]" } else { "" };
    let filter_line = if app.sys_proc_filter.is_empty() && !app.sys_proc_filter_editing {
        format!(" {title} ({total}){kernel_label}  /:filter k:kernel T:flat <->:hscroll")
    } else {
        format!(" {title} ({total}){kernel_label}  /{}{cursor}", app.sys_proc_filter)
    };
    frame.render_widget(Paragraph::new(filter_line).style(filter_style), chunks[0]);

    let block = Block::default().borders(Borders::ALL).title(
        if total > 0 { format!(" [{}/{}]", scroll + 1, total) } else { String::new() }
    );
    let inner = block.inner(chunks[1]);
    frame.render_widget(block, chunks[1]);

    if inner.height == 0 || inner.width == 0 { return; }

    // Header
    let header_str = "  PID  CPU%      MEM  COMMAND";
    let hoff = app.proc_table_hscroll;
    let w = inner.width as usize;
    let hdr_display: String = header_str.chars().skip(hoff).take(w).collect();
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(hdr_display, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );

    let max_rows = (inner.height as usize).saturating_sub(1);
    for (row_idx, (depth, p)) in filtered.iter().skip(scroll).take(max_rows).enumerate() {
        let y = inner.y + 1 + row_idx as u16;
        let is_cursor = row_idx == 0;

        let indent = if *depth > 0 {
            let prefix_spaces = "  ".repeat(depth.saturating_sub(1));
            format!("{}|-- ", prefix_spaces)
        } else {
            String::new()
        };

        let display_name = if !p.cmdline.is_empty() { &p.cmdline } else { &p.name };
        let line_str = format!(
            "{:>5} {:5.1} {:>8}  {}{}",
            p.pid, p.cpu_percent,
            common::format_kb(p.rss),
            indent,
            display_name,
        );

        let display: String = line_str.chars().skip(hoff).take(w).collect();
        let padded = format!("{:<width$}", display, width = w);

        let style = if is_cursor {
            Style::default().bg(Color::Rgb(40, 40, 80)).fg(Color::White).add_modifier(Modifier::BOLD)
        } else if p.cpu_percent > 80.0 {
            Style::default().fg(Color::Red)
        } else if p.cpu_percent > 40.0 {
            Style::default().fg(Color::Yellow)
        } else if p.cpu_percent > 0.1 {
            Style::default().fg(Color::Green)
        } else {
            Style::default().fg(Color::DarkGray)
        };

        frame.render_widget(
            Paragraph::new(Span::styled(padded, style)),
            Rect::new(inner.x, y, inner.width, 1),
        );
    }
}

fn render_rxtx_box(frame: &mut Frame, area: Rect, name: &str, in_hist: &[f64], out_hist: &[f64]) {
    let in_cur = in_hist.last().copied().unwrap_or(0.0);
    let out_cur = out_hist.last().copied().unwrap_or(0.0);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(Line::from(vec![
            Span::styled(format!(" {} ", name), Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::styled("v", Style::default().fg(Color::Green)),
            Span::raw(format!("{}/s ", common::format_bytes(in_cur))),
            Span::styled("^", Style::default().fg(Color::Red)),
            Span::raw(format!("{}/s", common::format_bytes(out_cur))),
        ]));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 2 { return; }

    let spark_areas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(inner);

    let in_max = in_hist.iter().cloned().fold(0.0_f64, f64::max).max(1.0);
    let in_data: Vec<u64> = in_hist.iter().map(|v| (v / in_max * 100.0) as u64).collect();
    frame.render_widget(
        Sparkline::default()
            .block(Block::default()
                .title(Span::styled(format!(" max {}", common::format_bytes(in_max)), Style::default().fg(Color::DarkGray)))
                .borders(Borders::BOTTOM)
                .border_style(Style::default().fg(Color::DarkGray)))
            .data(&in_data).max(100)
            .style(Style::default().fg(Color::Green)),
        spark_areas[0],
    );

    let out_max = out_hist.iter().cloned().fold(0.0_f64, f64::max).max(1.0);
    let out_data: Vec<u64> = out_hist.iter().map(|v| (v / out_max * 100.0) as u64).collect();
    frame.render_widget(
        Sparkline::default()
            .block(Block::default()
                .title(Span::styled(format!(" max {}", common::format_bytes(out_max)), Style::default().fg(Color::DarkGray))))
            .data(&out_data).max(100)
            .style(Style::default().fg(Color::Red)),
        spark_areas[1],
    );
}

// ── Status bar ───────────────────────────────────────────────────────

fn render_status_bar(frame: &mut Frame, app: &App, area: Rect) {
    let mut spans = vec![
        Span::styled(" q", Style::default().fg(Color::Yellow)),
        Span::raw(":quit  "),
        Span::styled("Tab", Style::default().fg(Color::Yellow)),
        Span::raw(":switch  "),
        Span::styled("1-7", Style::default().fg(Color::Yellow)),
        Span::raw(":tab  "),
        Span::styled("up/dn", Style::default().fg(Color::Yellow)),
        Span::raw(":scroll"),
    ];
    match app.current_tab {
        SystemTab::KernelLog => {
            spans.extend([
                Span::raw("  "),
                Span::styled("l", Style::default().fg(Color::Yellow)),
                Span::raw(":level  "),
                Span::styled("/", Style::default().fg(Color::Yellow)),
                Span::raw(":filter  "),
                Span::styled("c", Style::default().fg(Color::Yellow)),
                Span::raw(":clear"),
            ]);
        }
        SystemTab::Network => {
            spans.extend([
                Span::raw("  "),
                Span::styled("up/dn", Style::default().fg(Color::Yellow)),
                Span::raw(":select  "),
                Span::styled("Enter", Style::default().fg(Color::Yellow)),
                Span::raw(":details"),
            ]);
        }
        SystemTab::Connections => {
            spans.extend([
                Span::raw("  "),
                Span::styled("/", Style::default().fg(Color::Yellow)),
                Span::raw(":filter  "),
                Span::styled("c", Style::default().fg(Color::Yellow)),
                Span::raw(":clear  "),
                Span::styled("<->", Style::default().fg(Color::Yellow)),
                Span::raw(":hscroll"),
            ]);
        }
        SystemTab::Cpu => {
            spans.extend([
                Span::raw("  "),
                Span::styled("t", Style::default().fg(Color::Yellow)),
                Span::raw(":threads  "),
                Span::styled("T", Style::default().fg(Color::Yellow)),
                Span::raw(":tree  "),
                Span::styled("/", Style::default().fg(Color::Yellow)),
                Span::raw(":filter"),
            ]);
        }
        _ => {}
    }
    let status = Paragraph::new(Line::from(spans))
        .style(Style::default().bg(Color::DarkGray));
    frame.render_widget(status, area);
}
