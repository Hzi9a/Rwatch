use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Sparkline, Table};

use crate::app::{human_bytes, App, ProcessRow, View};

/// One color per resource, reused by the graphs, the detail blocks and the
/// matching columns of the process table.
pub mod theme {
    use ratatui::style::Color;

    pub const CPU: Color = Color::Green;
    pub const GPU: Color = Color::Magenta;
    pub const MEMORY: Color = Color::Blue;
    pub const MUTED: Color = Color::DarkGray;
}

const DEFAULT_HELP_PROCESSES: &str =
    "q quit | tab details | / search | ↑/↓ select | x stop | X force stop";
const DEFAULT_HELP_DETAILS: &str = "q quit | tab processes | c/g/m toggle panels";

pub fn draw(frame: &mut Frame, app: &mut App) {
    match app.view {
        View::Processes => draw_processes(frame, app),
        View::Details => draw_details(frame, app),
    }
}

fn draw_processes(frame: &mut Frame, app: &mut App) {
    let chunks = Layout::vertical([
        Constraint::Length(5),
        Constraint::Min(6),
        Constraint::Length(3),
        Constraint::Length(3),
    ])
    .split(frame.area());

    let stats = Layout::horizontal([Constraint::Fill(1); 3]).split(chunks[0]);
    render_stat(
        frame,
        stats[0],
        "CPU",
        app.cpu_percent,
        &app.cpu_history,
        theme::CPU,
        true,
    );
    render_stat(
        frame,
        stats[1],
        "GPU",
        app.gpu_percent,
        &app.gpu_history,
        theme::GPU,
        app.gpu_available,
    );
    render_stat(
        frame,
        stats[2],
        "MEM",
        app.memory_percent,
        &app.memory_history,
        theme::MEMORY,
        true,
    );

    draw_table(frame, app, chunks[1]);
    draw_search(frame, app, chunks[2]);

    let has_status = app.status.is_some();
    let help = if app.search_mode {
        "type to filter | enter apply | esc clear | ↑/↓ select"
    } else {
        app.status.as_deref().unwrap_or(DEFAULT_HELP_PROCESSES)
    };
    draw_help(frame, chunks[3], help, has_status);
}

fn render_stat(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    percent: f32,
    history: &[u64],
    color: Color,
    available: bool,
) {
    let block = Block::default()
        .title(if available {
            format!("{title}  {percent:.0}%")
        } else {
            format!("{title}  n/a")
        })
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(color));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if !available {
        let note = Paragraph::new("no telemetry")
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme::MUTED));
        frame.render_widget(note, inner);
        return;
    }

    let graph = Sparkline::default()
        .data(history.iter().copied())
        .max(100)
        .style(Style::default().fg(color));
    frame.render_widget(graph, inner);
}

fn draw_table(frame: &mut Frame, app: &mut App, area: Rect) {
    let header = Row::new(["PID", "NAME", "CPU%", "MEM", "GPU%", "VRAM"])
        .style(Style::default().fg(theme::MUTED).add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = app
        .filtered
        .iter()
        .map(|&index| process_row(&app.processes[index], app.gpu_available))
        .collect();

    let widths = [
        Constraint::Length(7),
        Constraint::Min(10),
        Constraint::Length(6),
        Constraint::Length(8),
        Constraint::Length(6),
        Constraint::Length(8),
    ];

    let table = Table::new(rows, widths)
        .header(header)
        .block(
            Block::default()
                .title(format!("Processes ({})", app.filtered.len()))
                .title_alignment(Alignment::Center)
                .borders(Borders::ALL),
        )
        .row_highlight_style(Style::default().bg(Color::DarkGray));

    frame.render_stateful_widget(table, area, &mut app.table_state);
}

fn process_row(process: &ProcessRow, gpu_available: bool) -> Row<'static> {
    let gpu = if gpu_available {
        process
            .gpu
            .map(|usage| format!("{usage:.1}"))
            .unwrap_or_else(|| "—".to_string())
    } else {
        "—".to_string()
    };
    let vram = if gpu_available {
        process
            .gpu_memory
            .map(human_bytes)
            .unwrap_or_else(|| "—".to_string())
    } else {
        "—".to_string()
    };

    Row::new(vec![
        Cell::from(process.pid.to_string()).style(Style::default().fg(theme::MUTED)),
        Cell::from(process.name.clone()),
        Cell::from(format!("{:.1}", process.cpu)).style(Style::default().fg(theme::CPU)),
        Cell::from(human_bytes(process.memory)).style(Style::default().fg(theme::MEMORY)),
        Cell::from(gpu).style(Style::default().fg(theme::GPU)),
        Cell::from(vram).style(Style::default().fg(theme::GPU)),
    ])
}

fn draw_search(frame: &mut Frame, app: &App, area: Rect) {
    let title = if app.search_mode {
        "Search (typing)"
    } else {
        "Search"
    };
    let block = Block::default()
        .title(title)
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if app.search_mode {
            theme::CPU
        } else {
            theme::MUTED
        }));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let text = if app.query.is_empty() {
        Line::from(Span::styled(
            "press / to filter processes",
            Style::default().fg(theme::MUTED),
        ))
    } else {
        Line::from(vec![
            Span::styled("/", Style::default().fg(theme::MUTED)),
            Span::raw(app.query.clone()),
        ])
    };
    frame.render_widget(Paragraph::new(text), inner);

    if app.search_mode {
        let width = app.query.chars().count() as u16;
        let x = (inner.x + 1 + width).min(inner.x + inner.width.saturating_sub(1));
        frame.set_cursor_position((x, inner.y));
    }
}

fn draw_help(frame: &mut Frame, area: Rect, text: &str, status: bool) {
    let paragraph = Paragraph::new(text.to_string())
        .style(Style::default().fg(if status {
            theme::CPU
        } else {
            theme::MUTED
        }))
        .block(
            Block::default()
                .title("Help")
                .title_alignment(Alignment::Center)
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme::MUTED)),
        );
    frame.render_widget(paragraph, area);
}

fn draw_details(frame: &mut Frame, app: &App) {
    let chunks =
        Layout::vertical([Constraint::Min(3), Constraint::Length(3)]).split(frame.area());

    let panels = collect_panels(app);

    if panels.is_empty() {
        let empty = Paragraph::new("No panels enabled. Press c/g/m to toggle panels.")
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .title("rwatch")
                    .title_alignment(Alignment::Center)
                    .borders(Borders::ALL),
            );
        frame.render_widget(empty, centered(chunks[0], 48, 3));
    } else {
        let rects = dwindle(chunks[0], panels.len());
        for (panel, rect) in panels.into_iter().zip(rects) {
            render_panel(frame, rect, panel);
        }
    }

    draw_help(frame, chunks[1], DEFAULT_HELP_DETAILS, false);
}

struct Panel<'a> {
    title: &'static str,
    color: Color,
    lines: Vec<Line<'static>>,
    history: &'a [u64],
}

fn collect_panels(app: &App) -> Vec<Panel<'_>> {
    let mut panels = Vec::new();

    if app.show_cpu {
        let mut lines: Vec<Line<'static>> = app
            .cpu_info
            .iter()
            .map(|line| Line::from(line.clone()))
            .collect();
        lines.extend(
            app.cpu_usages
                .iter()
                .enumerate()
                .map(|(index, usage)| Line::from(format!("CPU {index}: {usage:.1}%"))),
        );
        panels.push(Panel {
            title: "CPU",
            color: theme::CPU,
            lines,
            history: &app.cpu_history,
        });
    }

    if app.show_gpu {
        let lines = app.gpu_info.iter().map(|line| Line::from(line.clone())).collect();
        panels.push(Panel {
            title: "GPU",
            color: theme::GPU,
            lines,
            history: &app.gpu_history,
        });
    }

    if app.show_memory {
        let lines = app
            .memory_info
            .iter()
            .map(|line| Line::from(line.clone()))
            .collect();
        panels.push(Panel {
            title: "Memory",
            color: theme::MEMORY,
            lines,
            history: &app.memory_history,
        });
    }

    panels
}

fn render_panel(frame: &mut Frame, area: Rect, panel: Panel) {
    let block = Block::default()
        .title(panel.title)
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(panel.color));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 4 {
        frame.render_widget(Paragraph::new(panel.lines), inner);
        return;
    }

    let [body, graph] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(3)]).areas(inner);
    frame.render_widget(Paragraph::new(panel.lines), body);
    frame.render_widget(
        Sparkline::default()
            .data(panel.history.iter().copied())
            .max(100)
            .style(Style::default().fg(panel.color)),
        graph,
    );
}

/// Dwindle split: halve what's left each time, letting the last panel absorb
/// the remainder. 1 -> 100%, 2 -> 50/50, 3 -> 50/25/25.
fn dwindle(area: Rect, count: usize) -> Vec<Rect> {
    let mut rects = Vec::with_capacity(count);
    let mut remaining = area;

    for _ in 1..count {
        let [head, tail] =
            Layout::vertical([Constraint::Fill(1), Constraint::Fill(1)]).areas(remaining);
        rects.push(head);
        remaining = tail;
    }

    if count > 0 {
        rects.push(remaining);
    }
    rects
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let [row] = Layout::vertical([Constraint::Length(height)])
        .flex(Flex::Center)
        .areas(area);
    let [cell] = Layout::horizontal([Constraint::Length(width)])
        .flex(Flex::Center)
        .areas(row);
    cell
}
