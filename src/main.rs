mod api;
mod cache;
mod model;
mod tui;
mod status;

use std::time::Instant;

use anyhow::{Context, Result};
use clap::Parser;

use crate::api::{fetch_usage_data, read_oauth_token};
use crate::tui::App;

#[derive(Parser)]
#[command(name = "copilot-usage", about = "GitHub Copilot usage dashboard")]
struct Cli {
    /// Refresh interval in seconds (default: 600 = 10 minutes)
    #[arg(long, default_value_t = 600)]
    refresh: u64,
}

fn main() -> Result<std::process::ExitCode> {
    let cli = Cli::parse();
    let token = read_oauth_token()?;

    // Fetch initial data before entering TUI — fail fast with a clear error
    let initial_data =
        fetch_usage_data(&token).context("failed to fetch initial usage data from API")?;

    let mut app = App {
        data: initial_data,
        error_message: None,
        refresh_secs: cli.refresh,
        last_fetch: Instant::now(),
    };

    // Initialize terminal
    let mut terminal = tui::init_terminal().context("failed to initialize terminal")?;

    // Run the event loop; ensure terminal is restored on exit (including errors)
    let result = tui::run_event_loop(&mut terminal, &mut app, || fetch_usage_data(&token));

    // Always restore terminal, even if the event loop returned an error
    tui::restore_terminal();

    result?;
    Ok(std::process::ExitCode::SUCCESS)
}
