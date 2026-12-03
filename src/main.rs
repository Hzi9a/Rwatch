mod app;
mod ui;

use std::time::{Duration, Instant};

use clap::Parser;
use crossterm::event::{self, Event, KeyEventKind};

use crate::app::{App, View};

/// A simple system monitor TUI built with ratatui.
#[derive(Parser, Debug)]
#[command(version, about)]
struct Args {
    /// Start on the detailed CPU panel
    #[arg(short, long)]
    cpu: bool,

    /// Start on the detailed GPU panel
    #[arg(short, long)]
    gpu: bool,

    /// Start on the detailed memory panel
    #[arg(short, long)]
    memory: bool,
}

fn main() -> std::io::Result<()> {
    let args = Args::parse();

    // Passing any flag opens the detailed view with just those panels;
    // otherwise start on the process view (Tab switches at runtime).
    let any_selected = args.cpu || args.gpu || args.memory;
    let show_cpu = args.cpu || !any_selected;
    let show_gpu = args.gpu || !any_selected;
    let show_memory = args.memory || !any_selected;
    let view = if any_selected {
        View::Details
    } else {
        View::Processes
    };

    let mut app = App::new(show_cpu, show_gpu, show_memory, view);

    ratatui::run(|terminal| {
        let mut last_tick = Instant::now();
        loop {
            terminal.draw(|frame| ui::draw(frame, &mut app))?;

            if event::poll(Duration::from_millis(200))?
                && let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
            {
                app.handle_key(key.code);
            }

            // Refresh on a wall-clock tick so held keys can't starve updates.
            if last_tick.elapsed() >= Duration::from_secs(1) {
                app.refresh();
                last_tick = Instant::now();
            }

            if app.should_quit {
                break Ok(());
            }
        }
    })
}
