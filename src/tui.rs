use std::io;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use chrono::{DateTime, Local, Utc};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::layout::{Alignment, Constraint, Layout, Margin};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Gauge, Padding, Paragraph};
use ratatui::{DefaultTerminal, Frame};

use crate::model::CopilotUsageResponse;

// Copilot color palette
const PURPLE: Color = Color::Rgb(136, 96, 208);
const BLUE: Color = Color::Rgb(79, 139, 255);

/// Application state for the TUI dashboard.
pub struct App {
    pub data: CopilotUsageResponse,
    pub error_message: Option<String>,
    pub refresh_secs: u64,
    pub last_fetch: Instant,
}

/// Block-letter ASCII "COPILOT" logo.
const LOGO: &str = r#"
 ██████╗  ██████╗ ██████╗ ██╗██╗      ██████╗ ████████╗
██╔════╝ ██╔═══██╗██╔══██╗██║██║     ██╔═══██╗╚══██╔══╝
██║      ██║   ██║██████╔╝██║██║     ██║   ██║   ██║   
██║      ██║   ██║██╔═══╝ ██║██║     ██║   ██║   ██║   
╚██████╗ ╚██████╔╝██║     ██║███████╗╚██████╔╝   ██║   
 ╚═════╝  ╚═════╝ ╚═╝     ╚═╝╚══════╝ ╚═════╝    ╚═╝   
 "#;

/// Initialize the terminal: enter alternate screen and enable raw mode.
pub fn init_terminal() -> Result<DefaultTerminal> {
    enable_raw_mode().context("failed to enable raw mode")?;
    execute!(io::stdout(), EnterAlternateScreen).context("failed to enter alternate screen")?;
    let terminal = ratatui::init();
    Ok(terminal)
}

/// Restore the terminal: leave alternate screen and disable raw mode.
pub fn restore_terminal() {
    // Best-effort cleanup — don't propagate errors since we may be in a panic
    let _ = disable_raw_mode();
    let _ = execute!(io::stdout(), LeaveAlternateScreen);
    ratatui::restore();
}

/// Run the TUI event loop. Returns when the user presses 'q' or Esc.
pub fn run_event_loop<F>(terminal: &mut DefaultTerminal, app: &mut App, mut fetch: F) -> Result<()>
where
    F: FnMut() -> Result<CopilotUsageResponse>,
{
    let refresh_interval = Duration::from_secs(app.refresh_secs);

    loop {
        terminal
            .draw(|frame| render(frame, app))
            .context("failed to draw frame")?;

        if event::poll(Duration::from_secs(1)).context("failed to poll events")?
            && let Event::Key(key) = event::read().context("failed to read event")?
            && key.kind == KeyEventKind::Press
        {
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => break,
                _ => {}
            }
        }

        // Check if refresh interval has elapsed
        if app.last_fetch.elapsed() >= refresh_interval {
            match fetch() {
                Ok(data) => {
                    app.data = data;
                    app.error_message = None;
                }
                Err(e) => {
                    app.error_message = Some(format!("Failed to refresh: {e}"));
                }
            }
            app.last_fetch = Instant::now();
        }
    }

    Ok(())
}

/// Render the full TUI dashboard.
fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();

    // Outer block with double border
    let outer_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(PURPLE));
    let inner = outer_block.inner(area);
    frame.render_widget(outer_block, area);

    // Vertical layout: logo, gauge section, time info, footer
    let [logo_area, gauge_area, info_area, footer_area] = Layout::vertical([
        Constraint::Length(8), // Logo (6 lines) + subtitle + spacing
        Constraint::Length(4), // Gauge + label
        Constraint::Length(5), // Time info block
        Constraint::Length(1), // Footer
    ])
    .areas(inner);

    render_logo(frame, logo_area);
    render_gauge(frame, gauge_area, app);
    render_time_info(frame, info_area, app);
    render_footer(frame, footer_area, app);
}

/// Render the block-letter COPILOT logo and subtitle.
fn render_logo(frame: &mut Frame, area: ratatui::layout::Rect) {
    let logo_lines: Vec<Line> = LOGO
        .lines()
        .map(|line| Line::from(Span::styled(line, Style::default().fg(PURPLE))))
        .collect();

    let mut lines = logo_lines;
    lines.push(Line::from(Span::styled(
        "Usage Dashboard",
        Style::default().fg(BLUE).bold(),
    )));

    let paragraph = Paragraph::new(lines).alignment(Alignment::Center);
    frame.render_widget(paragraph, area);
}

/// Render the quota gauge with numeric and percentage labels.
fn render_gauge(frame: &mut Frame, area: ratatui::layout::Rect, app: &App) {
    let pi = &app.data.quota_snapshots.premium_interactions;
    let ratio = (pi.percent_remaining / 100.0).clamp(0.0, 1.0);

    let gauge_color = gauge_color_for_percent(pi.percent_remaining);

    let [heading_area, gauge_bar_area, sublabel_area] = Layout::vertical([
        Constraint::Length(1), // heading
        Constraint::Length(1), // gauge bar
        Constraint::Length(1), // sub-label
    ])
    .areas(area.inner(Margin {
        horizontal: 2,
        vertical: 0,
    }));

    // Heading
    let heading = Paragraph::new(Line::from(Span::styled(
        "Premium Interactions",
        Style::default().fg(BLUE).bold(),
    )));
    frame.render_widget(heading, heading_area);

    // Gauge bar with numeric label
    let label = format!("{} / {}", pi.remaining, pi.entitlement);
    let gauge = Gauge::default()
        .gauge_style(Style::default().fg(gauge_color))
        .ratio(ratio)
        .label(Span::styled(label, Style::default().fg(Color::White)));
    frame.render_widget(gauge, gauge_bar_area);

    // Sub-label
    let sublabel = Paragraph::new(Line::from(Span::styled(
        format!("▸ {:.1}% remaining", pi.percent_remaining),
        Style::default().fg(Color::DarkGray),
    )));
    frame.render_widget(sublabel, sublabel_area);
}

/// Render the time information block (reset date, countdown, query timestamp).
fn render_time_info(frame: &mut Frame, area: ratatui::layout::Rect, app: &App) {
    let inner_area = area.inner(Margin {
        horizontal: 2,
        vertical: 0,
    });

    let block = Block::bordered()
        .border_style(Style::default().fg(PURPLE))
        .padding(Padding::horizontal(1));
    let block_inner = block.inner(inner_area);
    frame.render_widget(block, inner_area);

    let reset_str = app
        .data
        .reset_date_local()
        .map(|dt| format_local_datetime(&dt))
        .unwrap_or_else(|_| "unknown".to_string());

    let countdown_str = app
        .data
        .reset_date_utc()
        .map(format_countdown)
        .unwrap_or_else(|_| "unknown".to_string());

    let queried_str = app
        .data
        .quota_snapshots
        .premium_interactions
        .timestamp_local()
        .map(|dt| format_local_datetime(&dt))
        .unwrap_or_else(|_| "unknown".to_string());

    // Show error message if present
    let mut lines = vec![
        Line::from(vec![
            Span::styled("Resets    ", Style::default().fg(Color::DarkGray)),
            Span::styled(reset_str, Style::default().fg(Color::White)),
        ]),
        Line::from(vec![
            Span::styled("In        ", Style::default().fg(Color::DarkGray)),
            Span::styled(countdown_str, Style::default().fg(Color::White).bold()),
        ]),
        Line::from(vec![
            Span::styled("Queried   ", Style::default().fg(Color::DarkGray)),
            Span::styled(queried_str, Style::default().fg(Color::White)),
        ]),
    ];

    if let Some(ref err) = app.error_message {
        lines.push(Line::from(Span::styled(
            err.clone(),
            Style::default().fg(Color::Red),
        )));
    }

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, block_inner);
}

/// Render the footer with refresh interval and quit hint.
fn render_footer(frame: &mut Frame, area: ratatui::layout::Rect, app: &App) {
    let refresh_display = format_refresh_interval(app.refresh_secs);
    let footer_text = format!("Refreshes every {refresh_display} · Press 'q' to quit");
    let paragraph = Paragraph::new(Line::from(Span::styled(
        footer_text,
        Style::default().fg(Color::DarkGray),
    )))
    .alignment(Alignment::Center);
    frame.render_widget(paragraph, area);
}

/// Pick the gauge fill color based on percent remaining.
pub fn gauge_color_for_percent(percent: f64) -> Color {
    if percent > 50.0 {
        PURPLE
    } else if percent >= 25.0 {
        Color::Yellow
    } else {
        Color::Red
    }
}

/// Format a local datetime for display (e.g., "Mar 31, 2026 7:00 PM").
fn format_local_datetime(dt: &DateTime<Local>) -> String {
    dt.format("%b %d, %Y %-I:%M %p %Z").to_string()
}

/// Format the countdown from now until the reset datetime.
pub fn format_countdown(reset: DateTime<Utc>) -> String {
    let now = Utc::now();
    if reset <= now {
        return "expired".to_string();
    }

    let diff = reset - now;
    let total_secs = diff.num_seconds();
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let seconds = total_secs % 60;

    if hours > 0 {
        format!("{hours}h {minutes:02}m {seconds:02}s")
    } else if minutes > 0 {
        format!("{minutes}m {seconds:02}s")
    } else {
        format!("{seconds}s")
    }
}

/// Format refresh interval in human-readable form (e.g., "10m", "5m", "90s").
pub fn format_refresh_interval(secs: u64) -> String {
    if secs >= 60 && secs.is_multiple_of(60) {
        format!("{}m", secs / 60)
    } else {
        format!("{secs}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeDelta;

    #[test]
    fn countdown_hours_minutes_seconds() {
        let reset =
            Utc::now() + TimeDelta::hours(5) + TimeDelta::minutes(23) + TimeDelta::seconds(14);
        let result = format_countdown(reset);
        // Should contain hours, minutes, seconds
        assert!(result.contains('h'), "should contain hours: {result}");
        assert!(result.contains('m'), "should contain minutes: {result}");
        assert!(result.contains('s'), "should contain seconds: {result}");
    }

    #[test]
    fn countdown_minutes_only() {
        let reset = Utc::now() + TimeDelta::minutes(5) + TimeDelta::seconds(30);
        let result = format_countdown(reset);
        assert!(!result.contains('h'), "should not contain hours: {result}");
        assert!(result.contains('m'), "should contain minutes: {result}");
        assert!(result.contains('s'), "should contain seconds: {result}");
    }

    #[test]
    fn countdown_seconds_only() {
        let reset = Utc::now() + TimeDelta::seconds(45);
        let result = format_countdown(reset);
        assert!(!result.contains('h'), "should not contain hours: {result}");
        assert!(
            !result.contains('m'),
            "should not contain minutes: {result}"
        );
        assert!(result.ends_with('s'), "should end with 's': {result}");
    }

    #[test]
    fn countdown_expired() {
        let reset = Utc::now() - TimeDelta::hours(1);
        let result = format_countdown(reset);
        assert_eq!(result, "expired");
    }

    #[test]
    fn countdown_exactly_now() {
        let reset = Utc::now();
        let result = format_countdown(reset);
        // At or before now should be expired
        assert_eq!(result, "expired");
    }

    #[test]
    fn gauge_color_healthy() {
        assert_eq!(gauge_color_for_percent(75.0), PURPLE);
        assert_eq!(gauge_color_for_percent(51.0), PURPLE);
    }

    #[test]
    fn gauge_color_warning() {
        assert_eq!(gauge_color_for_percent(50.0), Color::Yellow);
        assert_eq!(gauge_color_for_percent(25.0), Color::Yellow);
        assert_eq!(gauge_color_for_percent(35.0), Color::Yellow);
    }

    #[test]
    fn gauge_color_critical() {
        assert_eq!(gauge_color_for_percent(24.9), Color::Red);
        assert_eq!(gauge_color_for_percent(0.0), Color::Red);
    }

    #[test]
    fn refresh_interval_minutes() {
        assert_eq!(format_refresh_interval(600), "10m");
        assert_eq!(format_refresh_interval(300), "5m");
        assert_eq!(format_refresh_interval(60), "1m");
    }

    #[test]
    fn refresh_interval_seconds() {
        assert_eq!(format_refresh_interval(90), "90s");
        assert_eq!(format_refresh_interval(45), "45s");
    }
}
