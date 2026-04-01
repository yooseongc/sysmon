use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::collector;
use crate::collector::kernel_log::LogLevel;

#[derive(Clone)]
pub enum MonitorMode {
    System,
    Process { pid: Option<u32>, name: Option<String> },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SystemTab {
    Cpu,
    Memory,
    Disk,
    Network,
    Connections,
    Interrupts,
    KernelLog,
}

impl SystemTab {
    pub const ALL: [SystemTab; 7] = [
        SystemTab::Cpu,
        SystemTab::Memory,
        SystemTab::Disk,
        SystemTab::Network,
        SystemTab::Connections,
        SystemTab::Interrupts,
        SystemTab::KernelLog,
    ];

    pub fn title(self) -> &'static str {
        match self {
            SystemTab::Cpu => "CPU",
            SystemTab::Memory => "Memory",
            SystemTab::Disk => "Disk I/O",
            SystemTab::Network => "Network",
            SystemTab::Connections => "Connections",
            SystemTab::Interrupts => "IRQ",
            SystemTab::KernelLog => "Kernel Log",
        }
    }

    pub fn index(self) -> usize {
        match self {
            SystemTab::Cpu => 0,
            SystemTab::Memory => 1,
            SystemTab::Disk => 2,
            SystemTab::Network => 3,
            SystemTab::Connections => 4,
            SystemTab::Interrupts => 5,
            SystemTab::KernelLog => 6,
        }
    }
}

#[derive(Clone)]
pub struct ProcessEvent {
    pub pid: u32,
    pub name: String,
    pub event_type: EventType,
    pub age_secs: u64,
}

#[derive(Clone, Copy, PartialEq)]
pub enum EventType {
    Born,
    Exited,
}

#[derive(Clone)]
pub enum Alert {
    CpuHigh(f64),
    MemHigh(f64),
    DiskUtilHigh(String, f64),
    SwapHigh(f64),
}

const HISTORY_LEN: usize = 300; // 5 minutes at 1-second intervals

pub struct App {
    pub mode: MonitorMode,
    pub interval_secs: f64,
    pub should_quit: bool,
    pub current_tab: SystemTab,

    // System mode data
    pub cpu_data: collector::cpu::CpuData,
    pub cpu_history: Vec<Vec<f64>>,
    pub cpu_show_threads: bool,
    pub cpu_top_procs: Vec<collector::process::ProcessData>,
    pub proc_table_scroll: usize,
    pub proc_table_hscroll: usize,
    pub sys_proc_filter: String,
    pub sys_proc_filter_editing: bool,
    pub hide_kernel_procs: bool,
    pub memory_data: collector::memory::MemoryData,
    pub memory_history: Vec<f64>,
    pub disk_data: Vec<collector::disk::DiskData>,
    /// Per-device history: device_name → (read_bytes_history, write_bytes_history)
    pub disk_history: Vec<(String, Vec<f64>, Vec<f64>)>,
    pub network_data: Vec<collector::network::NetworkData>,
    /// Per-interface history: iface_name → (rx_bytes_history, tx_bytes_history)
    pub network_history: Vec<(String, Vec<f64>, Vec<f64>)>,
    pub conntrack: collector::network::ConntrackInfo,
    pub nfqueue: Vec<collector::network::NfqueueInfo>,
    pub socket_summary: collector::network::SocketSummary,
    pub net_selected_iface: usize,
    pub net_table_offset: usize,
    pub net_show_overlay: bool,
    pub net_iface_stats: Option<collector::network::InterfaceStats>,
    pub mem_top_procs: Vec<collector::process::ProcessData>,
    pub interrupt_data: Vec<collector::interrupts::InterruptData>,
    pub interrupt_num_cpus: usize,
    pub irq_scroll: usize,
    pub irq_hscroll: usize,
    pub irq_filter: String,
    pub irq_filter_editing: bool,
    pub kernel_logs: Vec<collector::kernel_log::KernelLogEntry>,
    pub kernel_log_scroll: u16,
    pub kernel_log_min_level: LogLevel,
    pub kernel_log_filter: String,
    pub kernel_log_filter_editing: bool,

    // TCP connections (Connections tab)
    pub tcp_connections: Vec<collector::tcp::TcpConnection>,
    pub tcp_state_summary: collector::tcp::TcpStateSummary,
    pub conn_scroll: usize,
    pub conn_hscroll: usize,
    pub conn_filter: String,
    pub conn_filter_editing: bool,

    // Memory extended
    pub top_slabs: Vec<collector::memory::SlabEntry>,

    // Process events (birth/death)
    pub process_events: Vec<ProcessEvent>,
    prev_pids: std::collections::HashSet<u32>,

    // Alerts
    pub active_alerts: Vec<Alert>,

    // CPU tree view
    pub cpu_show_tree: bool,

    // TCP collection throttle
    tcp_tick_counter: u32,

    // Process mode data
    pub processes: Vec<collector::process::ProcessData>,
    pub process_sort: ProcessSort,
    pub process_selected: usize,
    pub process_filter: String,
    pub filter_editing: bool,

    // Internal state for delta calculations
    prev_cpu: Option<collector::cpu::RawCpuData>,
    prev_disk: Option<Vec<collector::disk::RawDiskData>>,
    prev_network: Option<Vec<collector::network::RawNetworkData>>,
    prev_process: Option<Vec<collector::process::RawProcessData>>,
    prev_interrupt: Option<collector::interrupts::RawInterruptData>,

    // Tick counter for age tracking
    tick_count: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProcessSort {
    Cpu,
    Memory,
    Pid,
}

impl App {
    pub fn new(mode: MonitorMode, interval_ms: u64) -> Self {
        Self {
            mode,
            interval_secs: interval_ms as f64 / 1000.0,
            should_quit: false,
            current_tab: SystemTab::Cpu,
            cpu_data: collector::cpu::CpuData::default(),
            cpu_history: vec![],
            cpu_show_threads: false,
            cpu_top_procs: vec![],
            proc_table_scroll: 0,
            proc_table_hscroll: 0,
            sys_proc_filter: String::new(),
            sys_proc_filter_editing: false,
            hide_kernel_procs: false,
            memory_data: collector::memory::MemoryData::default(),
            memory_history: vec![],
            disk_data: vec![],
            disk_history: vec![],
            network_data: vec![],
            network_history: vec![],
            conntrack: collector::network::ConntrackInfo::default(),
            nfqueue: vec![],
            socket_summary: collector::network::SocketSummary::default(),
            net_selected_iface: 0,
            net_table_offset: 0,
            net_show_overlay: false,
            net_iface_stats: None,
            mem_top_procs: vec![],
            interrupt_data: vec![],
            interrupt_num_cpus: 0,
            irq_scroll: 0,
            irq_hscroll: 0,
            irq_filter: String::new(),
            irq_filter_editing: false,
            kernel_logs: vec![],
            kernel_log_scroll: 0,
            kernel_log_min_level: LogLevel::Debug,
            kernel_log_filter: String::new(),
            kernel_log_filter_editing: false,
            // TCP connections
            tcp_connections: vec![],
            tcp_state_summary: collector::tcp::TcpStateSummary::default(),
            conn_scroll: 0,
            conn_hscroll: 0,
            conn_filter: String::new(),
            conn_filter_editing: false,
            // Memory extended
            top_slabs: vec![],
            // Process events
            process_events: vec![],
            prev_pids: std::collections::HashSet::new(),
            // Alerts
            active_alerts: vec![],
            // CPU tree view
            cpu_show_tree: false,
            // TCP throttle
            tcp_tick_counter: 0,
            // Process mode
            processes: vec![],
            process_sort: ProcessSort::Cpu,
            process_selected: 0,
            process_filter: String::new(),
            filter_editing: false,
            prev_cpu: None,
            prev_disk: None,
            prev_network: None,
            prev_process: None,
            prev_interrupt: None,
            tick_count: 0,
        }
    }

    pub async fn on_tick(&mut self) -> Result<()> {
        match &self.mode {
            MonitorMode::System => self.collect_system().await,
            MonitorMode::Process { .. } => self.collect_processes().await,
        }
    }

    async fn collect_system(&mut self) -> Result<()> {
        self.tick_count += 1;

        // CPU
        let raw_cpu = collector::cpu::read_raw()?;
        if let Some(prev) = &self.prev_cpu {
            self.cpu_data = collector::cpu::calculate(prev, &raw_cpu, self.interval_secs);
            // Push total CPU to history
            if self.cpu_history.is_empty() {
                self.cpu_history.resize(self.cpu_data.cores.len() + 1, vec![]);
            }
            self.cpu_history[0].push(self.cpu_data.total_usage);
            if self.cpu_history[0].len() > HISTORY_LEN {
                self.cpu_history[0].remove(0);
            }
            for (i, core) in self.cpu_data.cores.iter().enumerate() {
                self.cpu_history[i + 1].push(core.usage);
                if self.cpu_history[i + 1].len() > HISTORY_LEN {
                    self.cpu_history[i + 1].remove(0);
                }
            }
        }
        self.prev_cpu = Some(raw_cpu);

        // Memory
        self.memory_data = collector::memory::read()?;
        self.memory_history.push(self.memory_data.used_percent);
        if self.memory_history.len() > HISTORY_LEN {
            self.memory_history.remove(0);
        }

        // Top slabs
        self.top_slabs = collector::memory::read_top_slabs();

        // Disk
        let raw_disk = collector::disk::read_raw()?;
        if let Some(prev) = &self.prev_disk {
            self.disk_data = collector::disk::calculate(prev, &raw_disk, self.interval_secs);
            // Update disk history per device
            for d in &self.disk_data {
                let entry = self.disk_history.iter_mut().find(|(name, _, _)| name == &d.name);
                if let Some((_, read_hist, write_hist)) = entry {
                    read_hist.push(d.read_bytes_per_sec);
                    if read_hist.len() > HISTORY_LEN { read_hist.remove(0); }
                    write_hist.push(d.write_bytes_per_sec);
                    if write_hist.len() > HISTORY_LEN { write_hist.remove(0); }
                } else {
                    self.disk_history.push((
                        d.name.clone(),
                        vec![d.read_bytes_per_sec],
                        vec![d.write_bytes_per_sec],
                    ));
                }
            }
        }
        self.prev_disk = Some(raw_disk);

        // Network
        let raw_net = collector::network::read_raw()?;
        if let Some(prev) = &self.prev_network {
            self.network_data = collector::network::calculate(prev, &raw_net, self.interval_secs);
            // Update network history per interface
            for n in &self.network_data {
                let entry = self.network_history.iter_mut().find(|(name, _, _)| name == &n.name);
                if let Some((_, rx_hist, tx_hist)) = entry {
                    rx_hist.push(n.rx_bytes_per_sec);
                    if rx_hist.len() > HISTORY_LEN { rx_hist.remove(0); }
                    tx_hist.push(n.tx_bytes_per_sec);
                    if tx_hist.len() > HISTORY_LEN { tx_hist.remove(0); }
                } else {
                    self.network_history.push((
                        n.name.clone(),
                        vec![n.rx_bytes_per_sec],
                        vec![n.tx_bytes_per_sec],
                    ));
                }
            }
        }
        self.prev_network = Some(raw_net);

        // Interrupts
        let raw_irq = collector::interrupts::read_raw()?;
        self.interrupt_num_cpus = raw_irq.num_cpus;
        if let Some(prev) = &self.prev_interrupt {
            self.interrupt_data = collector::interrupts::calculate(prev, &raw_irq, self.interval_secs);
        }
        self.prev_interrupt = Some(raw_irq);

        // Conntrack, nfqueue, socket summary
        self.conntrack = collector::network::read_conntrack();
        self.nfqueue = collector::network::read_nfqueue();
        self.socket_summary = collector::network::read_socket_summary();

        // Interface stats overlay
        if self.net_show_overlay {
            if let Some(iface) = self.network_data.get(self.net_selected_iface) {
                self.net_iface_stats = collector::network::read_interface_stats(&iface.name);
            }
        }

        // Kernel Log
        self.kernel_logs = collector::kernel_log::read()?;

        // Processes (for CPU and Memory tabs)
        let raw_proc = collector::process::read_raw()?;
        if let Some(prev) = &self.prev_process {
            let mut all_procs = collector::process::calculate(prev, &raw_proc, self.interval_secs);

            // Build pid→name map for TCP and process events
            let pid_name_map: std::collections::HashMap<u32, String> = all_procs
                .iter()
                .map(|p| (p.pid, p.name.clone()))
                .collect();

            // Current PID set for process events
            let current_pids: std::collections::HashSet<u32> = all_procs
                .iter()
                .map(|p| p.pid)
                .collect();

            // Process events: born and exited
            if !self.prev_pids.is_empty() {
                // New PIDs = born
                for &pid in &current_pids {
                    if !self.prev_pids.contains(&pid) {
                        let name = pid_name_map.get(&pid).cloned().unwrap_or_default();
                        self.process_events.push(ProcessEvent {
                            pid,
                            name,
                            event_type: EventType::Born,
                            age_secs: 0,
                        });
                    }
                }
                // Missing PIDs = exited
                for &pid in &self.prev_pids {
                    if !current_pids.contains(&pid) {
                        // We don't have the name anymore, try from previous top procs
                        let name = self.cpu_top_procs.iter()
                            .chain(self.mem_top_procs.iter())
                            .find(|p| p.pid == pid)
                            .map(|p| p.name.clone())
                            .unwrap_or_else(|| format!("pid{}", pid));
                        self.process_events.push(ProcessEvent {
                            pid,
                            name,
                            event_type: EventType::Exited,
                            age_secs: 0,
                        });
                    }
                }
                // Age existing events
                for ev in &mut self.process_events {
                    ev.age_secs += 1;
                }
                // Keep last 50
                if self.process_events.len() > 50 {
                    let drain_count = self.process_events.len() - 50;
                    self.process_events.drain(0..drain_count);
                }
            }
            self.prev_pids = current_pids;

            // TCP connections: collect every 5 ticks
            self.tcp_tick_counter += 1;
            if self.tcp_tick_counter >= 5 {
                self.tcp_tick_counter = 0;
                if let Ok((conns, summary)) = collector::tcp::read() {
                    self.tcp_connections = conns;
                    self.tcp_state_summary = summary;
                }
            }

            // Top 100 by CPU — sort, take top 100, then re-sort remainder for memory
            all_procs.sort_by(|a, b| {
                b.cpu_percent.partial_cmp(&a.cpu_percent).unwrap_or(std::cmp::Ordering::Equal)
            });
            let cpu_procs: Vec<_> = all_procs.iter().take(100).cloned().collect();
            self.cpu_top_procs = cpu_procs;

            // Top 100 by Memory
            all_procs.sort_by(|a, b| b.rss.cmp(&a.rss));
            all_procs.truncate(100);
            self.mem_top_procs = all_procs;

            // Populate VMA counts, cmdline, and swap_kb for top procs
            for p in &mut self.cpu_top_procs {
                p.vma_count = collector::process::read_vma_count(p.pid);
                p.cmdline = collector::process::read_cmdline(p.pid);
                p.swap_kb = collector::process::read_process_swap(p.pid);
            }
            for p in &mut self.mem_top_procs {
                p.vma_count = collector::process::read_vma_count(p.pid);
                p.cmdline = collector::process::read_cmdline(p.pid);
                p.swap_kb = collector::process::read_process_swap(p.pid);
            }
        }
        self.prev_process = Some(raw_proc);

        // Alerts
        self.active_alerts.clear();
        if self.cpu_data.total_usage > 90.0 {
            self.active_alerts.push(Alert::CpuHigh(self.cpu_data.total_usage));
        }
        if self.memory_data.used_percent > 90.0 {
            self.active_alerts.push(Alert::MemHigh(self.memory_data.used_percent));
        }
        for d in &self.disk_data {
            if d.io_util_percent > 90.0 {
                self.active_alerts.push(Alert::DiskUtilHigh(d.name.clone(), d.io_util_percent));
            }
        }
        if self.memory_data.swap_used_percent > 80.0 {
            self.active_alerts.push(Alert::SwapHigh(self.memory_data.swap_used_percent));
        }

        Ok(())
    }

    async fn collect_processes(&mut self) -> Result<()> {
        let raw = collector::process::read_raw()?;
        if let Some(prev) = &self.prev_process {
            self.processes = collector::process::calculate(prev, &raw, self.interval_secs);

            // Filter by name if process mode with name filter
            if let MonitorMode::Process { name: Some(name), .. } = &self.mode {
                let name = name.clone();
                self.processes.retain(|p| p.name.contains(name.as_str()));
            }
            // Filter by PID if process mode with pid
            if let MonitorMode::Process { pid: Some(pid), .. } = self.mode {
                self.processes.retain(|p| p.pid == pid);
            }

            // Apply user filter
            if !self.process_filter.is_empty() {
                let filter = self.process_filter.to_lowercase();
                self.processes.retain(|p| {
                    p.name.to_lowercase().contains(&filter)
                        || p.pid.to_string().contains(&filter)
                });
            }

            // Clamp selection after filtering
            if !self.processes.is_empty() {
                self.process_selected = self.process_selected.min(self.processes.len() - 1);
            } else {
                self.process_selected = 0;
            }

            // Sort
            match self.process_sort {
                ProcessSort::Cpu => self.processes.sort_by(|a, b| {
                    b.cpu_percent.partial_cmp(&a.cpu_percent).unwrap_or(std::cmp::Ordering::Equal)
                }),
                ProcessSort::Memory => self.processes.sort_by(|a, b| b.rss.cmp(&a.rss)),
                ProcessSort::Pid => self.processes.sort_by(|a, b| a.pid.cmp(&b.pid)),
            }
        }
        self.prev_process = Some(raw);

        // Also collect system-level CPU/memory for context
        let raw_cpu = collector::cpu::read_raw()?;
        if let Some(prev) = &self.prev_cpu {
            self.cpu_data = collector::cpu::calculate(prev, &raw_cpu, self.interval_secs);
        }
        self.prev_cpu = Some(raw_cpu);
        self.memory_data = collector::memory::read()?;

        Ok(())
    }

    /// Keep net_table_offset in sync with net_selected_iface (visible window ~10 rows)
    fn adjust_net_offset(&mut self) {
        let visible = 10usize; // approximate visible rows in network table
        if self.net_selected_iface < self.net_table_offset {
            self.net_table_offset = self.net_selected_iface;
        } else if self.net_selected_iface >= self.net_table_offset + visible {
            self.net_table_offset = self.net_selected_iface.saturating_sub(visible - 1);
        }
    }

    pub fn has_alert_for_tab(&self, tab: SystemTab) -> bool {
        self.active_alerts.iter().any(|a| match a {
            Alert::CpuHigh(_) => tab == SystemTab::Cpu,
            Alert::MemHigh(_) => tab == SystemTab::Memory,
            Alert::SwapHigh(_) => tab == SystemTab::Memory,
            Alert::DiskUtilHigh(_, _) => tab == SystemTab::Disk,
        })
    }

    pub fn filtered_kernel_logs(&self) -> Vec<&collector::kernel_log::KernelLogEntry> {
        self.kernel_logs
            .iter()
            .filter(|e| e.level <= self.kernel_log_min_level)
            .filter(|e| {
                if self.kernel_log_filter.is_empty() {
                    return true;
                }
                let f = self.kernel_log_filter.to_lowercase();
                e.service.to_lowercase().contains(&f)
                    || e.message.to_lowercase().contains(&f)
                    || e.facility.to_lowercase().contains(&f)
            })
            .collect()
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        // Connection filter editing mode
        if self.conn_filter_editing {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => self.conn_filter_editing = false,
                KeyCode::Char(c) => { self.conn_filter.push(c); self.conn_scroll = 0; }
                KeyCode::Backspace => { self.conn_filter.pop(); self.conn_scroll = 0; }
                _ => {}
            }
            return;
        }

        // IRQ filter editing mode
        if self.irq_filter_editing {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => self.irq_filter_editing = false,
                KeyCode::Char(c) => { self.irq_filter.push(c); self.irq_scroll = 0; }
                KeyCode::Backspace => { self.irq_filter.pop(); self.irq_scroll = 0; }
                _ => {}
            }
            return;
        }

        // System proc filter editing mode (CPU/Memory tabs)
        if self.sys_proc_filter_editing {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => self.sys_proc_filter_editing = false,
                KeyCode::Char(c) => { self.sys_proc_filter.push(c); self.proc_table_scroll = 0; }
                KeyCode::Backspace => { self.sys_proc_filter.pop(); self.proc_table_scroll = 0; }
                _ => {}
            }
            return;
        }

        // Kernel log filter editing mode
        if self.kernel_log_filter_editing {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => self.kernel_log_filter_editing = false,
                KeyCode::Char(c) => self.kernel_log_filter.push(c),
                KeyCode::Backspace => { self.kernel_log_filter.pop(); }
                _ => {}
            }
            return;
        }

        // Process filter editing mode
        if self.filter_editing {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => self.filter_editing = false,
                KeyCode::Char(c) => self.process_filter.push(c),
                KeyCode::Backspace => { self.process_filter.pop(); }
                _ => {}
            }
            return;
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.should_quit = true;
            }
            // Tab switching
            KeyCode::Tab => {
                let idx = self.current_tab.index();
                let next = (idx + 1) % SystemTab::ALL.len();
                self.current_tab = SystemTab::ALL[next];
            }
            KeyCode::BackTab => {
                let idx = self.current_tab.index();
                let prev = if idx == 0 { SystemTab::ALL.len() - 1 } else { idx - 1 };
                self.current_tab = SystemTab::ALL[prev];
            }
            KeyCode::Char('1') => self.current_tab = SystemTab::Cpu,
            KeyCode::Char('2') => self.current_tab = SystemTab::Memory,
            KeyCode::Char('3') => self.current_tab = SystemTab::Disk,
            KeyCode::Char('4') => self.current_tab = SystemTab::Network,
            KeyCode::Char('5') => self.current_tab = SystemTab::Connections,
            KeyCode::Char('6') => self.current_tab = SystemTab::Interrupts,
            KeyCode::Char('7') => self.current_tab = SystemTab::KernelLog,

            // Navigation
            KeyCode::Up => {
                if matches!(self.mode, MonitorMode::Process { .. }) {
                    self.process_selected = self.process_selected.saturating_sub(1);
                } else if self.current_tab == SystemTab::KernelLog {
                    self.kernel_log_scroll = self.kernel_log_scroll.saturating_sub(1);
                } else if self.current_tab == SystemTab::Network {
                    self.net_selected_iface = self.net_selected_iface.saturating_sub(1);
                    self.adjust_net_offset();
                } else if self.current_tab == SystemTab::Interrupts {
                    self.irq_scroll = self.irq_scroll.saturating_sub(1);
                } else if self.current_tab == SystemTab::Connections {
                    self.conn_scroll = self.conn_scroll.saturating_sub(1);
                } else if self.current_tab == SystemTab::Cpu || self.current_tab == SystemTab::Memory {
                    self.proc_table_scroll = self.proc_table_scroll.saturating_sub(1);
                }
            }
            KeyCode::Down => {
                if matches!(self.mode, MonitorMode::Process { .. }) {
                    if !self.processes.is_empty() {
                        self.process_selected =
                            (self.process_selected + 1).min(self.processes.len() - 1);
                    }
                } else if self.current_tab == SystemTab::KernelLog {
                    self.kernel_log_scroll = self.kernel_log_scroll.saturating_add(1);
                } else if self.current_tab == SystemTab::Network && !self.network_data.is_empty() {
                    self.net_selected_iface =
                        (self.net_selected_iface + 1).min(self.network_data.len() - 1);
                    self.adjust_net_offset();
                } else if self.current_tab == SystemTab::Interrupts {
                    self.irq_scroll = self.irq_scroll.saturating_add(1);
                } else if self.current_tab == SystemTab::Connections {
                    self.conn_scroll = self.conn_scroll.saturating_add(1);
                } else if self.current_tab == SystemTab::Cpu || self.current_tab == SystemTab::Memory {
                    self.proc_table_scroll = self.proc_table_scroll.saturating_add(1);
                }
            }
            KeyCode::Home => {
                if self.current_tab == SystemTab::Cpu || self.current_tab == SystemTab::Memory {
                    self.proc_table_scroll = 0;
                } else if self.current_tab == SystemTab::Connections {
                    self.conn_scroll = 0;
                }
            }
            KeyCode::End => {
                if self.current_tab == SystemTab::Cpu {
                    self.proc_table_scroll = self.cpu_top_procs.len().saturating_sub(1);
                } else if self.current_tab == SystemTab::Memory {
                    self.proc_table_scroll = self.mem_top_procs.len().saturating_sub(1);
                } else if self.current_tab == SystemTab::Connections {
                    self.conn_scroll = self.tcp_connections.len().saturating_sub(1);
                }
            }
            KeyCode::PageUp => match self.current_tab {
                SystemTab::Cpu | SystemTab::Memory => {
                    self.proc_table_scroll = self.proc_table_scroll.saturating_sub(20);
                }
                SystemTab::KernelLog => {
                    self.kernel_log_scroll = self.kernel_log_scroll.saturating_sub(20);
                }
                SystemTab::Interrupts => {
                    self.irq_scroll = self.irq_scroll.saturating_sub(20);
                }
                SystemTab::Network => {
                    self.net_selected_iface = self.net_selected_iface.saturating_sub(5);
                    self.adjust_net_offset();
                }
                SystemTab::Connections => {
                    self.conn_scroll = self.conn_scroll.saturating_sub(20);
                }
                _ => {}
            },
            KeyCode::PageDown => match self.current_tab {
                SystemTab::Cpu | SystemTab::Memory => {
                    self.proc_table_scroll = self.proc_table_scroll.saturating_add(20);
                }
                SystemTab::KernelLog => {
                    self.kernel_log_scroll = self.kernel_log_scroll.saturating_add(20);
                }
                SystemTab::Interrupts => {
                    self.irq_scroll = self.irq_scroll.saturating_add(20);
                }
                SystemTab::Network => {
                    if !self.network_data.is_empty() {
                        self.net_selected_iface =
                            (self.net_selected_iface + 5).min(self.network_data.len() - 1);
                        self.adjust_net_offset();
                    }
                }
                SystemTab::Connections => {
                    self.conn_scroll = self.conn_scroll.saturating_add(20);
                }
                _ => {}
            },
            KeyCode::Enter => {
                if self.current_tab == SystemTab::Network {
                    self.net_show_overlay = !self.net_show_overlay;
                    if self.net_show_overlay {
                        if let Some(iface) = self.network_data.get(self.net_selected_iface) {
                            self.net_iface_stats =
                                collector::network::read_interface_stats(&iface.name);
                        }
                    }
                }
            }
            KeyCode::Char('/') => {
                if matches!(self.mode, MonitorMode::Process { .. }) {
                    self.filter_editing = true;
                } else if self.current_tab == SystemTab::KernelLog {
                    self.kernel_log_filter_editing = true;
                } else if self.current_tab == SystemTab::Cpu || self.current_tab == SystemTab::Memory {
                    self.sys_proc_filter_editing = true;
                } else if self.current_tab == SystemTab::Interrupts {
                    self.irq_filter_editing = true;
                } else if self.current_tab == SystemTab::Connections {
                    self.conn_filter_editing = true;
                }
            }
            KeyCode::Char('l') => {
                if self.current_tab == SystemTab::KernelLog {
                    // Cycle min level: Debug → Info → Notice → Warning → Error → Critical → Debug
                    self.kernel_log_min_level = match self.kernel_log_min_level {
                        LogLevel::Debug => LogLevel::Info,
                        LogLevel::Info => LogLevel::Notice,
                        LogLevel::Notice => LogLevel::Warning,
                        LogLevel::Warning => LogLevel::Error,
                        LogLevel::Error => LogLevel::Critical,
                        _ => LogLevel::Debug,
                    };
                    self.kernel_log_scroll = 0;
                }
            }
            KeyCode::Char('c') if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                if self.current_tab == SystemTab::KernelLog {
                    self.kernel_log_filter.clear();
                    self.kernel_log_scroll = 0;
                } else if self.current_tab == SystemTab::Cpu || self.current_tab == SystemTab::Memory {
                    self.sys_proc_filter.clear();
                    self.proc_table_scroll = 0;
                } else if self.current_tab == SystemTab::Interrupts {
                    self.irq_filter.clear();
                    self.irq_scroll = 0;
                } else if self.current_tab == SystemTab::Connections {
                    self.conn_filter.clear();
                    self.conn_scroll = 0;
                }
            }
            KeyCode::Char('k') => {
                if self.current_tab == SystemTab::Cpu || self.current_tab == SystemTab::Memory {
                    self.hide_kernel_procs = !self.hide_kernel_procs;
                    self.proc_table_scroll = 0;
                }
            }
            KeyCode::Char('t') => {
                if self.current_tab == SystemTab::Cpu {
                    self.cpu_show_threads = !self.cpu_show_threads;
                }
            }
            KeyCode::Char('T') => {
                if self.current_tab == SystemTab::Cpu {
                    self.cpu_show_tree = !self.cpu_show_tree;
                }
            }
            KeyCode::Left => {
                match self.current_tab {
                    SystemTab::Cpu | SystemTab::Memory => {
                        self.proc_table_hscroll = self.proc_table_hscroll.saturating_sub(4);
                    }
                    SystemTab::Interrupts => {
                        self.irq_hscroll = self.irq_hscroll.saturating_sub(4);
                    }
                    SystemTab::Connections => {
                        self.conn_hscroll = self.conn_hscroll.saturating_sub(4);
                    }
                    _ => {}
                }
            }
            KeyCode::Right => {
                match self.current_tab {
                    SystemTab::Cpu | SystemTab::Memory => {
                        self.proc_table_hscroll = self.proc_table_hscroll.saturating_add(4);
                    }
                    SystemTab::Interrupts => {
                        self.irq_hscroll = self.irq_hscroll.saturating_add(4);
                    }
                    SystemTab::Connections => {
                        self.conn_hscroll = self.conn_hscroll.saturating_add(4);
                    }
                    _ => {}
                }
            }
            KeyCode::Char('s') => {
                if matches!(self.mode, MonitorMode::Process { .. }) {
                    self.process_sort = match self.process_sort {
                        ProcessSort::Cpu => ProcessSort::Memory,
                        ProcessSort::Memory => ProcessSort::Pid,
                        ProcessSort::Pid => ProcessSort::Cpu,
                    };
                }
            }
            _ => {}
        }
    }
}
