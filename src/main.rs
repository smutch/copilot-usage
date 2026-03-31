mod api;
mod cache;
mod model;
mod status;
mod tui;

use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};

use crate::api::{fetch_usage_data, read_oauth_token};
use crate::tui::App;

#[derive(Parser)]
#[command(name = "copilot-usage", about = "GitHub Copilot usage dashboard")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Launch the full TUI dashboard
    Dashboard {
        /// Refresh interval in seconds
        #[arg(long, default_value_t = 600)]
        refresh: u64,
    },

    /// Print a compact statusline (for tmux, neovim, etc.)
    Status {
        /// Show short format (numbers only, no bar)
        #[arg(long)]
        short: bool,

        /// Disable color output
        #[arg(long)]
        no_color: bool,

        /// Use tmux status-line color codes instead of ANSI escapes
        #[arg(long)]
        tmux: bool,

        /// Cache TTL in seconds (default: 300 = 5 minutes)
        #[arg(long, default_value_t = 300)]
        cache_ttl: u64,
    },
}

fn main() -> Result<std::process::ExitCode> {
    let cli = Cli::parse();

    match cli.command {
        None | Some(Command::Dashboard { .. }) => {
            let refresh = match &cli.command {
                Some(Command::Dashboard { refresh }) => *refresh,
                _ => 600,
            };
            run_dashboard(refresh)
        }
        Some(Command::Status {
            short,
            no_color,
            tmux,
            cache_ttl,
        }) => {
            run_status(short, no_color, tmux, cache_ttl);
            Ok(std::process::ExitCode::SUCCESS)
        }
    }
}

fn run_dashboard(refresh: u64) -> Result<std::process::ExitCode> {
    let token = read_oauth_token()?;

    // Fetch initial data before entering TUI — fail fast with a clear error
    let initial_data =
        fetch_usage_data(&token).context("failed to fetch initial usage data from API")?;

    let mut app = App {
        data: initial_data,
        error_message: None,
        refresh_secs: refresh,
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

fn run_status(short: bool, no_color: bool, tmux: bool, cache_ttl: u64) {
    let color = if no_color {
        status::ColorMode::None
    } else if tmux {
        status::ColorMode::Tmux
    } else {
        status::ColorMode::Ansi
    };
    let ttl = Duration::from_secs(cache_ttl);

    // Try cache first
    if let Some(data) = cache::read_cache(ttl) {
        println!("{}", status::format_status(&data, short, color));
        return;
    }

    // Cache miss or expired — try fetching from API
    let result = (|| -> Result<_> {
        let token = read_oauth_token()?;
        let data = fetch_usage_data(&token)?;
        // Write to cache for next time (best-effort)
        let _ = cache::write_cache(&data);
        Ok(data)
    })();

    match result {
        Ok(data) => {
            println!("{}", status::format_status(&data, short, color));
        }
        Err(_) => {
            // API failed — try stale cache as fallback
            if let Some(data) = cache::read_cache_stale() {
                println!("{}", status::format_status(&data, short, color));
            } else {
                println!("{}", status::format_status_error(color));
            }
        }
    }
}
