mod common;
mod process;
mod system;

use ratatui::prelude::*;

use crate::app::{App, MonitorMode};

pub fn render(frame: &mut Frame, app: &App) {
    match &app.mode {
        MonitorMode::System => system::render(frame, app),
        MonitorMode::Process { .. } => process::render(frame, app),
    }
}
