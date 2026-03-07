//! OAuth service for Google and GitHub authentication.

use anyhow::{Context, Result};
use serde::Deserialize;

/// Google OAuth token response.
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct GoogleTokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: u64,
    pub id_token: Option<String>,
}

/// Google user info from the userinfo endpoint.
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct GoogleUserInfo {
    pub id: String,
    pub email: String,
    pub verified_email: Option<bool>,
    pub name: Option<String>,
    pub picture: Option<String>,
}

/// GitHub OAuth token response.
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct GitHubTokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub scope: Option<String>,
}

/// GitHub user info from the user endpoint.
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct GitHubUserInfo {
    pub id: i64,
    pub login: String,
    pub name: Option<String>,
    pub email: Option<String>,
    pub avatar_url: Option<String>,
}

/// GitHub email from the user/emails endpoint.
#[derive(Debug, Deserialize)]
pub struct GitHubEmail {
    pub email: String,
    pub primary: bool,
    pub verified: bool,
}

/// Exchange Google authorization code for tokens.
pub async fn exchange_google_code(
    client: &reqwest::Client,
    client_id: &str,
    client_secret: &str,
    code: &str,
    redirect_uri: &str,
) -> Result<GoogleTokenResponse> {
    let params = [
        ("client_id", client_id),
        ("client_secret", client_secret),
        ("code", code),
        ("redirect_uri", redirect_uri),
        ("grant_type", "authorization_code"),
    ];

    let response = client
        .post("https://oauth2.googleapis.com/token")
        .form(&params)
        .send()
        .await
        .context("Failed to send token request to Google")?;

    if !response.status().is_success() {
        let error_text = response.text().await.unwrap_or_default();
        anyhow::bail!("Google token exchange failed: {}", error_text);
    }

    response
        .json()
        .await
        .context("Failed to parse Google token response")
}

/// Fetch Google user info using access token.
pub async fn fetch_google_user_info(
    client: &reqwest::Client,
    access_token: &str,
) -> Result<GoogleUserInfo> {
    let response = client
        .get("https://www.googleapis.com/oauth2/v2/userinfo")
        .bearer_auth(access_token)
        .send()
        .await
        .context("Failed to fetch Google user info")?;

    if !response.status().is_success() {
        let error_text = response.text().await.unwrap_or_default();
        anyhow::bail!("Failed to fetch Google user info: {}", error_text);
    }

    response
        .json()
        .await
        .context("Failed to parse Google user info")
}

/// Exchange GitHub authorization code for tokens.
pub async fn exchange_github_code(
    client: &reqwest::Client,
    client_id: &str,
    client_secret: &str,
    code: &str,
) -> Result<GitHubTokenResponse> {
    let params = [
        ("client_id", client_id),
        ("client_secret", client_secret),
        ("code", code),
    ];

    let response = client
        .post("https://github.com/login/oauth/access_token")
        .header("Accept", "application/json")
        .form(&params)
        .send()
        .await
        .context("Failed to send token request to GitHub")?;

    if !response.status().is_success() {
        let error_text = response.text().await.unwrap_or_default();
        anyhow::bail!("GitHub token exchange failed: {}", error_text);
    }

    response
        .json()
        .await
        .context("Failed to parse GitHub token response")
}

/// Fetch GitHub user info using access token.
pub async fn fetch_github_user_info(
    client: &reqwest::Client,
    access_token: &str,
) -> Result<GitHubUserInfo> {
    let response = client
        .get("https://api.github.com/user")
        .header("User-Agent", "Veracity-API")
        .bearer_auth(access_token)
        .send()
        .await
        .context("Failed to fetch GitHub user info")?;

    if !response.status().is_success() {
        let error_text = response.text().await.unwrap_or_default();
        anyhow::bail!("Failed to fetch GitHub user info: {}", error_text);
    }

    response
        .json()
        .await
        .context("Failed to parse GitHub user info")
}

/// Fetch GitHub user's primary email (some users don't expose email publicly).
pub async fn fetch_github_primary_email(
    client: &reqwest::Client,
    access_token: &str,
) -> Result<String> {
    let response = client
        .get("https://api.github.com/user/emails")
        .header("User-Agent", "Veracity-API")
        .bearer_auth(access_token)
        .send()
        .await
        .context("Failed to fetch GitHub emails")?;

    if !response.status().is_success() {
        let error_text = response.text().await.unwrap_or_default();
        anyhow::bail!("Failed to fetch GitHub emails: {}", error_text);
    }

    let emails: Vec<GitHubEmail> = response
        .json()
        .await
        .context("Failed to parse GitHub emails")?;

    // Find primary verified email
    emails
        .iter()
        .find(|e| e.primary && e.verified)
        .or_else(|| emails.iter().find(|e| e.verified))
        .map(|e| e.email.clone())
        .ok_or_else(|| anyhow::anyhow!("No verified email found for GitHub user"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_google_token_deserialize() {
        let json = r#"{"access_token":"ya29.xxx","token_type":"Bearer","expires_in":3600}"#;
        let token: GoogleTokenResponse = serde_json::from_str(json).unwrap();
        assert_eq!(token.token_type, "Bearer");
    }

    #[test]
    fn test_github_token_deserialize() {
        let json = r#"{"access_token":"gho_xxx","token_type":"bearer","scope":"user:email"}"#;
        let token: GitHubTokenResponse = serde_json::from_str(json).unwrap();
        assert_eq!(token.token_type, "bearer");
    }
}
