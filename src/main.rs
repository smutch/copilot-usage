use anyhow::{Context, Result};
use serde_json::Value;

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

fn main() -> Result<std::process::ExitCode> {
    // read the token file to a string
    let token_file: Value = serde_json::from_str(&std::fs::read_to_string(
        std::path::Path::new(&std::env::var("HOME").unwrap())
            .join(".config/github-copilot/apps.json"),
    )?)?;

    // take the first entry, regardless of it's key, and get the oauth_token field
    let token = extract_oauth_token(&token_file)?;

    // get the user info from the copilot internal API using the token
    let response: String = ureq::get("https://api.github.com/copilot_internal/user")
        .header("Authorization", &format!("Bearer {}", token))
        .call()?
        .body_mut()
        .read_to_string()?;

    println!("Response: {}", response);

    Ok(std::process::ExitCode::SUCCESS)
}
