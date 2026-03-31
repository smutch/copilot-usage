use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::model::CopilotUsageResponse;

/// Wrapper for the cached data, including a fetch timestamp.
#[derive(Debug, Serialize, Deserialize)]
struct CacheEntry {
    fetched_at: DateTime<Utc>,
    response: CopilotUsageResponse,
}

/// Resolve the cache directory path.
/// Uses $XDG_CACHE_HOME/copilot-usage/ if set, otherwise $HOME/.cache/copilot-usage/.
pub fn cache_dir() -> Result<PathBuf> {
    let base = if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        PathBuf::from(xdg)
    } else {
        let home = std::env::var("HOME").context("HOME environment variable not set")?;
        PathBuf::from(home).join(".cache")
    };
    Ok(base.join("copilot-usage"))
}

/// Path to the cache data file.
fn cache_file() -> Result<PathBuf> {
    Ok(cache_dir()?.join("data.json"))
}

/// Read cached data if it exists and is within the given TTL.
/// Returns `None` if the cache is missing, unreadable, or expired.
pub fn read_cache(ttl: Duration) -> Option<CopilotUsageResponse> {
    let path = cache_file().ok()?;
    let contents = std::fs::read_to_string(&path).ok()?;
    let entry: CacheEntry = serde_json::from_str(&contents).ok()?;

    let age = Utc::now().signed_duration_since(entry.fetched_at);
    if age.num_seconds() < 0 || age.to_std().ok()? > ttl {
        return None;
    }

    Some(entry.response)
}

/// Read cached data regardless of TTL (for fallback on API failure).
/// Returns `None` only if the cache is missing or unreadable.
pub fn read_cache_stale() -> Option<CopilotUsageResponse> {
    let path = cache_file().ok()?;
    let contents = std::fs::read_to_string(&path).ok()?;
    let entry: CacheEntry = serde_json::from_str(&contents).ok()?;
    Some(entry.response)
}

/// Write usage data to the cache file with the current timestamp.
pub fn write_cache(data: &CopilotUsageResponse) -> Result<()> {
    let dir = cache_dir()?;
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("failed to create cache directory: {}", dir.display()))?;

    let entry = CacheEntry {
        fetched_at: Utc::now(),
        response: data.clone(),
    };

    let json = serde_json::to_string(&entry).context("failed to serialize cache entry")?;
    let path = cache_file()?;
    std::fs::write(&path, json)
        .with_context(|| format!("failed to write cache file: {}", path.display()))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;
    use std::io::Write;

    /// Helper to create a valid CopilotUsageResponse for testing.
    fn sample_response() -> CopilotUsageResponse {
        serde_json::from_str(
            r#"{
                "quota_snapshots": {
                    "premium_interactions": {
                        "entitlement": 300,
                        "percent_remaining": 34.6,
                        "remaining": 103,
                        "timestamp_utc": "2026-03-30T23:14:00Z"
                    }
                },
                "quota_reset_date_utc": "2026-03-31T23:00:00Z"
            }"#,
        )
        .expect("valid sample JSON")
    }

    #[test]
    #[serial]
    fn write_and_read_cache_within_ttl() {
        let dir = tempfile::tempdir().expect("create temp dir");
        unsafe { std::env::set_var("XDG_CACHE_HOME", dir.path()) };

        let data = sample_response();
        write_cache(&data).expect("write should succeed");

        let cached = read_cache(Duration::from_secs(300));
        assert!(cached.is_some(), "should read back cached data within TTL");

        let cached = cached.unwrap();
        assert_eq!(
            cached.quota_snapshots.premium_interactions.remaining,
            data.quota_snapshots.premium_interactions.remaining
        );

        // Clean up env var
        unsafe { std::env::remove_var("XDG_CACHE_HOME") };
    }

    #[test]
    #[serial]
    fn read_cache_expired() {
        let dir = tempfile::tempdir().expect("create temp dir");
        unsafe { std::env::set_var("XDG_CACHE_HOME", dir.path()) };

        // Write a cache entry with a timestamp far in the past
        let entry = CacheEntry {
            fetched_at: Utc::now() - chrono::Duration::seconds(600),
            response: sample_response(),
        };
        let cache_path = dir.path().join("copilot-usage");
        std::fs::create_dir_all(&cache_path).unwrap();
        let mut f = std::fs::File::create(cache_path.join("data.json")).unwrap();
        f.write_all(serde_json::to_string(&entry).unwrap().as_bytes())
            .unwrap();

        let cached = read_cache(Duration::from_secs(300));
        assert!(cached.is_none(), "expired cache should return None");

        // But stale read should still work
        let stale = read_cache_stale();
        assert!(stale.is_some(), "stale read should return data");

        unsafe { std::env::remove_var("XDG_CACHE_HOME") };
    }

    #[test]
    #[serial]
    fn read_cache_missing_file() {
        let dir = tempfile::tempdir().expect("create temp dir");
        unsafe { std::env::set_var("XDG_CACHE_HOME", dir.path()) };

        let cached = read_cache(Duration::from_secs(300));
        assert!(cached.is_none(), "missing cache should return None");

        let stale = read_cache_stale();
        assert!(stale.is_none(), "missing cache stale should return None");

        unsafe { std::env::remove_var("XDG_CACHE_HOME") };
    }
}
