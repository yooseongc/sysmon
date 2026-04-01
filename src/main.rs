mod app;
mod collector;
mod event;
mod ui;

use anyhow::Result;
use clap::Parser;
use crossterm::{
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::prelude::*;
use std::io;

use app::{App, MonitorMode};
use event::{Event, EventHandler};

#[derive(Parser)]
#[command(name = "sysmon", about = "TUI system monitor for Linux")]
struct Cli {
    /// Monitor a specific process by PID
    #[arg(short, long)]
    pid: Option<u32>,

    /// Monitor a specific process by name
    #[arg(short = 'n', long)]
    name: Option<String>,

    /// Refresh interval in milliseconds
    #[arg(short = 'i', long, default_value = "1000")]
    interval: u64,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let mode = if let Some(pid) = cli.pid {
        MonitorMode::Process { pid: Some(pid), name: None }
    } else if let Some(name) = cli.name {
        MonitorMode::Process { pid: None, name: Some(name) }
    } else {
        MonitorMode::System
    };

    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Run app
    let mut app = App::new(mode, cli.interval);
    let event_handler = EventHandler::new(cli.interval);
    let result = run_app(&mut terminal, &mut app, &event_handler).await;

    // Restore terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen
    )?;
    terminal.show_cursor()?;

    if let Err(e) = result {
        eprintln!("Error: {e:?}");
    }

    Ok(())
}

async fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    event_handler: &EventHandler,
) -> Result<()> {
    loop {
        terminal.draw(|frame| ui::render(frame, app))?;

        match event_handler.next().await? {
            Event::Tick => {
                app.on_tick().await?;
            }
            Event::Key(key) => {
                app.on_key(key);
                if app.should_quit {
                    return Ok(());
                }
            }
            Event::Resize => {}
        }
    }
}
