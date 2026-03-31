use anyhow::{Context, Result};
use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CopilotUsageResponse {
    pub quota_snapshots: QuotaSnapshots,
    pub quota_reset_date_utc: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct QuotaSnapshots {
    pub premium_interactions: PremiumInteractions,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PremiumInteractions {
    pub entitlement: u32,
    pub percent_remaining: f64,
    pub remaining: u32,
    pub timestamp_utc: String,
}

impl CopilotUsageResponse {
    /// Parse the quota reset date string into a UTC datetime.
    pub fn reset_date_utc(&self) -> Result<DateTime<Utc>> {
        parse_utc_timestamp(&self.quota_reset_date_utc)
            .context("failed to parse quota_reset_date_utc")
    }

    /// Parse the quota reset date and convert to local timezone.
    pub fn reset_date_local(&self) -> Result<DateTime<Local>> {
        Ok(self.reset_date_utc()?.with_timezone(&Local))
    }
}

impl PremiumInteractions {
    /// Parse the snapshot timestamp string into a UTC datetime.
    pub fn timestamp_utc_parsed(&self) -> Result<DateTime<Utc>> {
        parse_utc_timestamp(&self.timestamp_utc).context("failed to parse timestamp_utc")
    }

    /// Parse the snapshot timestamp and convert to local timezone.
    pub fn timestamp_local(&self) -> Result<DateTime<Local>> {
        Ok(self.timestamp_utc_parsed()?.with_timezone(&Local))
    }

    /// Number of premium interactions used (entitlement minus remaining).
    #[allow(dead_code)]
    pub fn used(&self) -> u32 {
        self.entitlement.saturating_sub(self.remaining)
    }
}

/// Parse a UTC timestamp string in RFC 3339 format (e.g., "2026-03-31T23:00:00Z").
fn parse_utc_timestamp(s: &str) -> Result<DateTime<Utc>> {
    let dt = DateTime::parse_from_rfc3339(s)
        .with_context(|| format!("invalid RFC 3339 timestamp: {s}"))?;
    Ok(dt.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Datelike;

    const VALID_JSON: &str = r#"{
        "quota_snapshots": {
            "premium_interactions": {
                "entitlement": 300,
                "percent_remaining": 34.6,
                "remaining": 103,
                "timestamp_utc": "2026-03-30T23:14:00Z"
            }
        },
        "quota_reset_date_utc": "2026-03-31T23:00:00Z"
    }"#;

    #[test]
    fn deserialize_valid_response() {
        let resp: CopilotUsageResponse =
            serde_json::from_str(VALID_JSON).expect("valid JSON should deserialize");

        assert_eq!(resp.quota_snapshots.premium_interactions.entitlement, 300);
        assert_eq!(resp.quota_snapshots.premium_interactions.remaining, 103);
        assert!((resp.quota_snapshots.premium_interactions.percent_remaining - 34.6).abs() < 0.01);
        assert_eq!(
            resp.quota_snapshots.premium_interactions.timestamp_utc,
            "2026-03-30T23:14:00Z"
        );
        assert_eq!(resp.quota_reset_date_utc, "2026-03-31T23:00:00Z");
    }

    #[test]
    fn deserialize_missing_field() {
        let bad_json = r#"{
            "quota_snapshots": {
                "premium_interactions": {
                    "entitlement": 300,
                    "remaining": 103,
                    "timestamp_utc": "2026-03-30T23:14:00Z"
                }
            },
            "quota_reset_date_utc": "2026-03-31T23:00:00Z"
        }"#;

        let result: std::result::Result<CopilotUsageResponse, _> = serde_json::from_str(bad_json);
        assert!(result.is_err(), "missing percent_remaining should fail");
    }

    #[test]
    fn parse_valid_utc_timestamp() {
        let resp: CopilotUsageResponse =
            serde_json::from_str(VALID_JSON).expect("valid JSON should deserialize");

        let reset = resp.reset_date_utc().expect("should parse reset date");
        assert_eq!(reset.year(), 2026);
        assert_eq!(reset.month(), 3);
        assert_eq!(reset.day(), 31);
    }

    #[test]
    fn parse_invalid_timestamp() {
        let result = parse_utc_timestamp("not-a-date");
        assert!(result.is_err(), "invalid timestamp should fail");
    }

    #[test]
    fn parse_snapshot_timestamp() {
        let resp: CopilotUsageResponse =
            serde_json::from_str(VALID_JSON).expect("valid JSON should deserialize");

        let ts = resp
            .quota_snapshots
            .premium_interactions
            .timestamp_utc_parsed()
            .expect("should parse snapshot timestamp");
        assert_eq!(ts.year(), 2026);
        assert_eq!(ts.month(), 3);
        assert_eq!(ts.day(), 30);
    }

    #[test]
    fn used_count() {
        let resp: CopilotUsageResponse =
            serde_json::from_str(VALID_JSON).expect("valid JSON should deserialize");

        assert_eq!(resp.quota_snapshots.premium_interactions.used(), 197);
    }

    #[test]
    fn used_count_saturates() {
        // Edge case: remaining > entitlement (shouldn't happen but handle gracefully)
        let pi = PremiumInteractions {
            entitlement: 100,
            percent_remaining: 150.0,
            remaining: 150,
            timestamp_utc: "2026-03-30T23:14:00Z".to_string(),
        };
        assert_eq!(pi.used(), 0);
    }

    #[test]
    fn local_timezone_conversion() {
        let resp: CopilotUsageResponse =
            serde_json::from_str(VALID_JSON).expect("valid JSON should deserialize");

        // Just verify the conversion doesn't fail; the exact local time depends on timezone
        let _local = resp.reset_date_local().expect("should convert to local");
        let _local_ts = resp
            .quota_snapshots
            .premium_interactions
            .timestamp_local()
            .expect("should convert snapshot to local");
    }
}
