mod model;
mod tui;

use std::time::Instant;

use anyhow::{Context, Result};
use clap::Parser;
use serde_json::Value;

use crate::model::CopilotUsageResponse;
use crate::tui::App;

#[derive(Parser)]
#[command(name = "copilot-usage", about = "GitHub Copilot usage dashboard")]
struct Cli {
    /// Refresh interval in seconds (default: 600 = 10 minutes)
    #[arg(long, default_value_t = 600)]
    refresh: u64,
}

/// Read the OAuth token from the GitHub Copilot apps.json config file.
fn read_oauth_token() -> Result<String> {
    let home = std::env::var("HOME").context("HOME environment variable not set")?;
    let path = std::path::Path::new(&home).join(".config/github-copilot/apps.json");

    let contents = std::fs::read_to_string(&path)
        .with_context(|| format!("failed to read {}", path.display()))?;

    let token_file: Value =
        serde_json::from_str(&contents).context("failed to parse apps.json as JSON")?;

    extract_oauth_token(&token_file)
}

/// Extract the oauth_token from the apps.json structure.
/// Handles both flat and nested object shapes.
fn extract_oauth_token(token_value: &Value) -> Result<String> {
    // Try direct field first
    if let Some(s) = token_value.get("oauth_token").and_then(|v| v.as_str()) {
        return Ok(s.to_string());
    }

    // Ensure the value is an object, then search its values for an "oauth_token" string
    let map = token_value
        .as_object()
        .context("token JSON is not an object and does not contain \"oauth_token\" directly")?;

    let token_str = map
        .values()
        .find_map(|v| v.get("oauth_token").and_then(|s| s.as_str()))
        .context("no \"oauth_token\" string found in any object value")?;

    Ok(token_str.to_string())
}

/// Fetch Copilot usage data from the API.
fn fetch_usage_data(token: &str) -> Result<CopilotUsageResponse> {
    let response: String = ureq::get("https://api.github.com/copilot_internal/user")
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .context("API request failed")?
        .body_mut()
        .read_to_string()
        .context("failed to read API response body")?;

    let data: CopilotUsageResponse =
        serde_json::from_str(&response).context("failed to parse API response as usage data")?;

    Ok(data)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_token_flat_structure() {
        let json: Value =
            serde_json::from_str(r#"{"oauth_token": "ghu_abc123"}"#).expect("valid JSON");
        let token = extract_oauth_token(&json).expect("should extract token");
        assert_eq!(token, "ghu_abc123");
    }

    #[test]
    fn extract_token_nested_structure() {
        let json: Value =
            serde_json::from_str(r#"{"github.com": {"oauth_token": "ghu_nested456"}}"#)
                .expect("valid JSON");
        let token = extract_oauth_token(&json).expect("should extract token");
        assert_eq!(token, "ghu_nested456");
    }

    #[test]
    fn extract_token_missing() {
        let json: Value =
            serde_json::from_str(r#"{"some_other_key": "value"}"#).expect("valid JSON");
        let result = extract_oauth_token(&json);
        assert!(result.is_err(), "should fail when no oauth_token found");
    }

    #[test]
    fn extract_token_not_object() {
        let json: Value = serde_json::from_str(r#""just a string""#).expect("valid JSON");
        let result = extract_oauth_token(&json);
        assert!(result.is_err(), "should fail on non-object JSON");
    }
}
