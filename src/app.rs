use ratatui::widgets::TableState;
use sysinfo::{
    CpuRefreshKind, Gpus, MemoryRefreshKind, Pid, ProcessRefreshKind, ProcessesToUpdate,
    RefreshKind, Signal, System,
};

pub const HISTORY_LEN: usize = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// Default view: usage graphs on top, process table below.
    Processes,
    /// Detailed per-resource view, chosen with flags or Tab.
    Details,
}

#[derive(Debug, Clone)]
pub struct ProcessRow {
    pub pid: Pid,
    pub name: String,
    pub cpu: f32,
    pub memory: u64,
    pub gpu: Option<f32>,
    pub gpu_memory: Option<u64>,
}

#[derive(Debug)]
pub struct App {
    pub should_quit: bool,
    pub view: View,
    pub show_cpu: bool,
    pub show_gpu: bool,
    pub show_memory: bool,

    pub cpu_info: Vec<String>,
    pub cpu_usages: Vec<f32>,
    pub gpu_info: Vec<String>,
    pub memory_info: Vec<String>,

    pub cpu_percent: f32,
    pub gpu_percent: f32,
    pub memory_percent: f32,
    pub gpu_available: bool,
    pub cpu_history: Vec<u64>,
    pub gpu_history: Vec<u64>,
    pub memory_history: Vec<u64>,

    pub processes: Vec<ProcessRow>,
    /// Indices into `processes` that match the current query, sorted by CPU.
    pub filtered: Vec<usize>,
    pub query: String,
    pub search_mode: bool,
    pub table_state: TableState,
    pub status: Option<String>,

    system: System,
    gpus: Option<Gpus>,
    total_memory: u64,
}

impl App {
    pub fn new(show_cpu: bool, show_gpu: bool, show_memory: bool, view: View) -> Self {
        let mut system = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::everything())
                .with_memory(MemoryRefreshKind::everything()),
        )
        .expect("failed to initialize system information");

        system.refresh_cpu_all();
        system.refresh_memory();

        let gpus = Gpus::new_with_refreshed_list().ok();

        let mut app = Self {
            should_quit: false,
            view,
            show_cpu,
            show_gpu,
            show_memory,
            cpu_info: Vec::new(),
            cpu_usages: Vec::new(),
            gpu_info: Vec::new(),
            memory_info: Vec::new(),
            cpu_percent: 0.0,
            gpu_percent: 0.0,
            memory_percent: 0.0,
            gpu_available: false,
            cpu_history: Vec::new(),
            gpu_history: Vec::new(),
            memory_history: Vec::new(),
            processes: Vec::new(),
            filtered: Vec::new(),
            query: String::new(),
            search_mode: false,
            table_state: TableState::default(),
            status: None,
            system,
            gpus,
            total_memory: 0,
        };

        app.refresh();
        app
    }

    pub fn refresh(&mut self) {
        self.refresh_machine();
        if self.view == View::Processes {
            self.refresh_processes();
        }
    }

    pub fn selected_row(&self) -> Option<&ProcessRow> {
        let selected = self.table_state.selected()?;
        self.filtered
            .get(selected)
            .map(|&index| &self.processes[index])
    }

    fn refresh_machine(&mut self) {
        self.system.refresh_cpu_all();
        self.system.refresh_memory();

        match self.gpus.as_mut() {
            Some(gpus) => gpus.refresh(false),
            None => self.gpus = Gpus::new_with_refreshed_list().ok(),
        }

        self.cpu_usages = self.system.cpus().iter().map(|cpu| cpu.usage()).collect();
        self.cpu_percent = self.system.global_cpu_usage();
        self.total_memory = self.system.total_memory();
        self.memory_percent = if self.total_memory == 0 {
            0.0
        } else {
            self.system.used_memory() as f32 / self.total_memory as f32 * 100.0
        };
        self.gpu_percent = self.average_gpu_usage().unwrap_or(0.0);
        self.gpu_available = self
            .gpus
            .as_ref()
            .is_some_and(|gpus| gpus.iter().any(|gpu| gpu.usage().is_some()));

        push_sample(&mut self.cpu_history, clamp_percent(self.cpu_percent));
        push_sample(&mut self.gpu_history, clamp_percent(self.gpu_percent));
        push_sample(&mut self.memory_history, clamp_percent(self.memory_percent));

        self.rebuild_info();
    }

    fn average_gpu_usage(&self) -> Option<f32> {
        let gpus = self.gpus.as_ref()?;
        let mut total = 0.0;
        let mut count = 0;
        for gpu in gpus.iter() {
            if let Some(usage) = gpu.usage() {
                total += usage;
                count += 1;
            }
        }
        (count > 0).then(|| total / count as f32)
    }

    fn refresh_processes(&mut self) {
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_gpu_usage()
                .with_gpu_memory()
                .without_tasks(),
        );

        let mut rows: Vec<ProcessRow> = self
            .system
            .processes()
            .iter()
            // Kernel and userland threads are not real processes.
            .filter(|(_, process)| process.thread_kind().is_none())
            .map(|(pid, process)| ProcessRow {
                pid: *pid,
                name: process.name().to_string_lossy().into_owned(),
                cpu: process.cpu_usage(),
                memory: process.memory(),
                gpu: process.gpu_usage(),
                gpu_memory: process.gpu_memory(),
            })
            .collect();

        rows.sort_by(|a, b| {
            b.cpu
                .partial_cmp(&a.cpu)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.memory.cmp(&a.memory))
        });

        self.processes = rows;
        self.reapply_filter();
    }

    fn reapply_filter(&mut self) {
        let selected_pid = self.selected_row().map(|row| row.pid);
        let query = self.query.trim().to_lowercase();

        self.filtered = self
            .processes
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                query.is_empty()
                    || row.name.to_lowercase().contains(&query)
                    || row.pid.to_string().contains(&query)
            })
            .map(|(index, _)| index)
            .collect();

        let kept = selected_pid.and_then(|pid| {
            self.filtered
                .iter()
                .position(|&index| self.processes[index].pid == pid)
        });

        match kept {
            Some(position) => self.table_state.select(Some(position)),
            None if self.filtered.is_empty() => self.table_state.select(None),
            None => {
                let position = self
                    .table_state
                    .selected()
                    .unwrap_or(0)
                    .min(self.filtered.len() - 1);
                self.table_state.select(Some(position));
            }
        }
    }

    fn rebuild_info(&mut self) {
        self.cpu_info.clear();
        if let Some(cpu) = self.system.cpus().first() {
            self.cpu_info.push(format!("Name: {}", cpu.name()));
            self.cpu_info.push(format!("Brand: {}", cpu.brand()));
            self.cpu_info.push(format!("Frequency: {} MHz", cpu.frequency()));
            self.cpu_info.push(format!("Vendor: {}", cpu.vendor_id()));
        }

        self.gpu_info.clear();
        match self.gpus.as_ref() {
            None => self.gpu_info.push("GPU info unavailable".to_string()),
            Some(gpus) if gpus.is_empty() => self.gpu_info.push("No GPUs found".to_string()),
            Some(gpus) => {
                for (i, gpu) in gpus.iter().enumerate() {
                    self.gpu_info.push(format!("GPU {i}:"));
                    self.gpu_info
                        .push(format!("  Vendor: {}", gpu.vendor().unwrap_or("unknown")));
                    self.gpu_info
                        .push(format!("  Model: {}", gpu.model().unwrap_or("unknown")));
                    self.gpu_info.push(format!(
                        "  Usage: {}",
                        gpu.usage()
                            .map(|u| format!("{u:.1}%"))
                            .unwrap_or_else(|| "N/A".to_string())
                    ));
                    self.gpu_info.push(format!(
                        "  Memory: {} / {}",
                        gpu.used_memory()
                            .map(human_bytes)
                            .unwrap_or_else(|| "N/A".to_string()),
                        gpu.total_memory()
                            .map(human_bytes)
                            .unwrap_or_else(|| "N/A".to_string())
                    ));
                }
            }
        }

        self.memory_info.clear();
        self.memory_info
            .push(format!("Total memory: {}", human_bytes(self.system.total_memory())));
        self.memory_info
            .push(format!("Used memory:  {}", human_bytes(self.system.used_memory())));
        self.memory_info
            .push(format!("Total swap:   {}", human_bytes(self.system.total_swap())));
        self.memory_info
            .push(format!("Used swap:    {}", human_bytes(self.system.used_swap())));
    }

    pub fn handle_key(&mut self, code: crossterm::event::KeyCode) {
        use crossterm::event::KeyCode;

        if self.search_mode {
            match code {
                KeyCode::Char(c) => self.query.push(c),
                KeyCode::Backspace => {
                    self.query.pop();
                }
                KeyCode::Enter => self.search_mode = false,
                KeyCode::Esc => {
                    self.search_mode = false;
                    self.query.clear();
                }
                KeyCode::Up => self.move_selection(-1),
                KeyCode::Down => self.move_selection(1),
                _ => {}
            }
            self.reapply_filter();
            return;
        }

        self.status = None;

        match code {
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            KeyCode::Char('/') => self.search_mode = true,
            KeyCode::Tab => self.toggle_view(),
            KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
            KeyCode::Char('x') => self.stop_selected(Signal::Term),
            KeyCode::Char('X') => self.stop_selected(Signal::Kill),
            KeyCode::Char('c') if self.view == View::Details => self.show_cpu = !self.show_cpu,
            KeyCode::Char('g') if self.view == View::Details => self.show_gpu = !self.show_gpu,
            KeyCode::Char('m') if self.view == View::Details => {
                self.show_memory = !self.show_memory
            }
            _ => {}
        }
    }

    fn toggle_view(&mut self) {
        self.view = match self.view {
            View::Processes => View::Details,
            View::Details => View::Processes,
        };
        if self.view == View::Processes {
            self.refresh_processes();
        }
    }

    fn move_selection(&mut self, delta: isize) {
        if self.filtered.is_empty() {
            self.table_state.select(None);
            return;
        }
        let current = self.table_state.selected().unwrap_or(0) as isize;
        let next = (current + delta).clamp(0, self.filtered.len() as isize - 1);
        self.table_state.select(Some(next as usize));
    }

    fn stop_selected(&mut self, signal: Signal) {
        let Some(row) = self.selected_row().cloned() else {
            self.status = Some("No process selected".to_string());
            return;
        };

        let label = format!("{} ({})", row.name, row.pid);
        let signalled = self
            .system
            .process(row.pid)
            .and_then(|process| process.kill_with(signal))
            .unwrap_or(false);

        self.status = Some(if signalled {
            format!("Sent {signal:?} to {label}")
        } else {
            format!("Could not signal {label} (permission denied?)")
        });
    }
}

fn push_sample(history: &mut Vec<u64>, sample: u64) {
    history.push(sample);
    if history.len() > HISTORY_LEN {
        let excess = history.len() - HISTORY_LEN;
        history.drain(..excess);
    }
}

fn clamp_percent(percent: f32) -> u64 {
    percent.round().clamp(0.0, 100.0) as u64
}

pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}
