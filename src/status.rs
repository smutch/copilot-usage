use crate::model::CopilotUsageResponse;

/// Nerd Font Copilot icon (U+E370).
const COPILOT_ICON: &str = "\u{e370}";

/// ANSI escape: true-color purple (matches the TUI gauge).
const ANSI_PURPLE: &str = "\x1b[38;2;136;96;208m";
/// ANSI escape: yellow.
const ANSI_YELLOW: &str = "\x1b[33m";
/// ANSI escape: red.
const ANSI_RED: &str = "\x1b[31m";
/// ANSI escape: dim.
const ANSI_DIM: &str = "\x1b[2m";
/// ANSI escape: reset.
const ANSI_RESET: &str = "\x1b[0m";

/// Build a 10-character block bar for the given ratio (0.0 to 1.0).
///
/// Uses:
/// - `█` (U+2588) for fully filled cells
/// - `▓` (U+2593) for >=0.75 partial fill
/// - `▒` (U+2592) for >=0.45 partial fill
/// - `░` (U+2591) for >=0.25 partial fill or empty cells
fn build_bar(ratio: f64, width: usize) -> String {
    let ratio = ratio.clamp(0.0, 1.0);
    let filled_exact = ratio * width as f64;
    let full_cells = filled_exact as usize;
    let fractional = filled_exact - full_cells as f64;

    let mut bar = String::with_capacity(width * 4); // UTF-8 chars can be up to 3 bytes

    for _ in 0..full_cells {
        bar.push('\u{2588}'); // █
    }

    if full_cells < width {
        // Partial fill character based on fractional part
        if fractional >= 0.75 {
            bar.push('\u{2593}'); // ▓
        } else if fractional >= 0.45 {
            bar.push('\u{2592}'); // ▒
        } else if fractional >= 0.25 {
            bar.push('\u{2591}'); // ░
        } else {
            bar.push('\u{2591}'); // ░ (empty cell)
        }

        // Fill remaining with empty
        for _ in (full_cells + 1)..width {
            bar.push('\u{2591}'); // ░
        }
    }

    bar
}

/// Pick the ANSI color escape for the given percentage remaining.
fn color_for_percent(percent: f64) -> &'static str {
    if percent > 50.0 {
        ANSI_PURPLE
    } else if percent >= 25.0 {
        ANSI_YELLOW
    } else {
        ANSI_RED
    }
}

/// Format a compact statusline string from usage data.
///
/// This is a pure function (no I/O) for easy testing.
///
/// - `short`: if true, omit the block bar and show percentage in parens
/// - `color`: if true, include ANSI color escape sequences
pub fn format_status(data: &CopilotUsageResponse, short: bool, color: bool) -> String {
    let pi = &data.quota_snapshots.premium_interactions;
    let pct = pi.percent_remaining.round() as u32;

    if short {
        if color {
            let c = color_for_percent(pi.percent_remaining);
            format!(
                "{icon} {rem}/{ent} {c}({pct}%){reset}",
                icon = COPILOT_ICON,
                rem = pi.remaining,
                ent = pi.entitlement,
                c = c,
                pct = pct,
                reset = ANSI_RESET,
            )
        } else {
            format!(
                "{icon} {rem}/{ent} ({pct}%)",
                icon = COPILOT_ICON,
                rem = pi.remaining,
                ent = pi.entitlement,
                pct = pct,
            )
        }
    } else {
        let ratio = (pi.percent_remaining / 100.0).clamp(0.0, 1.0);
        let bar = build_bar(ratio, 10);

        if color {
            let c = color_for_percent(pi.percent_remaining);
            format!(
                "{icon} {rem}/{ent} {c}{bar} {pct}%{reset}",
                icon = COPILOT_ICON,
                rem = pi.remaining,
                ent = pi.entitlement,
                c = c,
                bar = bar,
                pct = pct,
                reset = ANSI_RESET,
            )
        } else {
            format!(
                "{icon} {rem}/{ent} {bar} {pct}%",
                icon = COPILOT_ICON,
                rem = pi.remaining,
                ent = pi.entitlement,
                bar = bar,
                pct = pct,
            )
        }
    }
}

/// Format the error/unavailable statusline output.
pub fn format_status_error(color: bool) -> String {
    if color {
        format!(
            "{dim}\u{26a0} {icon} --/--{reset}",
            dim = ANSI_DIM,
            icon = COPILOT_ICON,
            reset = ANSI_RESET,
        )
    } else {
        format!("\u{26a0} {icon} --/--", icon = COPILOT_ICON)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_response(remaining: u32, entitlement: u32, percent: f64) -> CopilotUsageResponse {
        serde_json::from_value(serde_json::json!({
            "quota_snapshots": {
                "premium_interactions": {
                    "entitlement": entitlement,
                    "percent_remaining": percent,
                    "remaining": remaining,
                    "timestamp_utc": "2026-03-30T23:14:00Z"
                }
            },
            "quota_reset_date_utc": "2026-03-31T23:00:00Z"
        }))
        .expect("valid sample JSON")
    }

    #[test]
    fn bar_full() {
        let bar = build_bar(1.0, 10);
        assert_eq!(bar, "██████████");
        assert_eq!(bar.chars().count(), 10);
    }

    #[test]
    fn bar_empty() {
        let bar = build_bar(0.0, 10);
        assert_eq!(bar, "░░░░░░░░░░");
        assert_eq!(bar.chars().count(), 10);
    }

    #[test]
    fn bar_half() {
        let bar = build_bar(0.5, 10);
        // 5 full cells, then partial at 0.0 -> ░, then 4 empty
        assert_eq!(bar, "█████░░░░░");
        assert_eq!(bar.chars().count(), 10);
    }

    #[test]
    fn bar_one_third() {
        let bar = build_bar(0.346, 10);
        // 3 full cells, fractional 0.46 -> ▒, 6 empty
        assert_eq!(bar, "███▒░░░░░░");
        assert_eq!(bar.chars().count(), 10);
    }

    #[test]
    fn bar_clamps_above_one() {
        let bar = build_bar(1.5, 10);
        assert_eq!(bar, "██████████");
    }

    #[test]
    fn bar_clamps_below_zero() {
        let bar = build_bar(-0.5, 10);
        assert_eq!(bar, "░░░░░░░░░░");
    }

    #[test]
    fn format_default_no_color() {
        let data = sample_response(103, 300, 34.6);
        let output = format_status(&data, false, false);
        assert!(output.contains('\u{e370}'), "should contain copilot icon");
        assert!(output.contains("103/300"), "should contain fraction");
        assert!(output.contains("35%"), "should contain rounded percentage");
        assert!(
            !output.contains("\x1b["),
            "should not contain ANSI escapes"
        );
        // Should contain bar characters
        assert!(
            output.contains('\u{2588}') || output.contains('\u{2591}'),
            "should contain bar chars"
        );
    }

    #[test]
    fn format_default_with_color() {
        let data = sample_response(103, 300, 34.6);
        let output = format_status(&data, false, true);
        assert!(
            output.contains(ANSI_YELLOW),
            "34.6% should use yellow: {output}"
        );
        assert!(
            output.contains(ANSI_RESET),
            "should contain reset: {output}"
        );
    }

    #[test]
    fn format_short_no_color() {
        let data = sample_response(103, 300, 34.6);
        let output = format_status(&data, true, false);
        assert!(output.contains("103/300"), "should contain fraction");
        assert!(output.contains("(35%)"), "should contain pct in parens");
        assert!(
            !output.contains('\u{2588}'),
            "should not contain bar chars"
        );
    }

    #[test]
    fn format_short_with_color() {
        let data = sample_response(103, 300, 34.6);
        let output = format_status(&data, true, true);
        assert!(output.contains(ANSI_YELLOW), "should use yellow");
        assert!(output.contains("(35%)"), "should contain pct in parens");
    }

    #[test]
    fn color_thresholds() {
        // Healthy (>50%)
        let data = sample_response(200, 300, 66.7);
        let output = format_status(&data, false, true);
        assert!(
            output.contains(ANSI_PURPLE),
            "66.7% should be purple: {output}"
        );

        // Warning (25-50%)
        let data = sample_response(90, 300, 30.0);
        let output = format_status(&data, false, true);
        assert!(
            output.contains(ANSI_YELLOW),
            "30% should be yellow: {output}"
        );

        // Critical (<25%)
        let data = sample_response(30, 300, 10.0);
        let output = format_status(&data, false, true);
        assert!(output.contains(ANSI_RED), "10% should be red: {output}");
    }

    #[test]
    fn error_format_with_color() {
        let output = format_status_error(true);
        assert!(output.contains("--/--"), "should contain placeholder");
        assert!(output.contains('\u{26a0}'), "should contain warning icon");
        assert!(output.contains(ANSI_DIM), "should be dimmed");
    }

    #[test]
    fn error_format_no_color() {
        let output = format_status_error(false);
        assert!(output.contains("--/--"), "should contain placeholder");
        assert!(
            !output.contains("\x1b["),
            "should not contain ANSI escapes"
        );
    }
}
