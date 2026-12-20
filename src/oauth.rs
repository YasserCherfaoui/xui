use anyhow::{anyhow, Context, Result};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use reqwest::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use url::Url;

pub const DEFAULT_REDIRECT_URI: &str = "http://127.0.0.1:8080/callback";
pub const AUTHORIZE_ENDPOINT: &str = "https://x.com/i/oauth2/authorize";
pub const TOKEN_ENDPOINT: &str = "https://api.x.com/2/oauth2/token";
pub const USERS_ME_ENDPOINT: &str = "https://api.x.com/2/users/me";
pub const DEFAULT_SCOPES: &str =
    "tweet.read tweet.write users.read like.read like.write offline.access";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PkcePair {
    pub verifier: String,
    pub challenge: String,
}

#[derive(Debug, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: Option<u64>,
    #[allow(dead_code)]
    pub token_type: Option<String>,
    #[allow(dead_code)]
    pub scope: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MeResponse {
    data: MeUser,
}

#[derive(Debug, Deserialize)]
struct MeUser {
    id: String,
    username: Option<String>,
}

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn random_token(byte_len: usize) -> Result<String> {
    let mut bytes = vec![0u8; byte_len];
    getrandom::getrandom(&mut bytes).map_err(|e| anyhow!("Failed to generate random bytes: {e}"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

pub fn compute_s256_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

pub fn generate_pkce_pair() -> Result<PkcePair> {
    let verifier = random_token(32)?;
    let challenge = compute_s256_challenge(&verifier);
    Ok(PkcePair {
        verifier,
        challenge,
    })
}

pub fn build_authorize_url(
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    code_challenge: &str,
) -> Result<String> {
    let mut url = Url::parse(AUTHORIZE_ENDPOINT).context("Invalid authorize endpoint URL")?;
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("scope", DEFAULT_SCOPES)
        .append_pair("state", state)
        .append_pair("code_challenge", code_challenge)
        .append_pair("code_challenge_method", "S256");
    Ok(url.to_string())
}

pub fn parse_bind_addr(redirect_uri: &str) -> Result<(String, String)> {
    let parsed = Url::parse(redirect_uri)
        .with_context(|| format!("Invalid redirect URI: {redirect_uri}"))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| anyhow!("Redirect URI must include a host: {redirect_uri}"))?;
    let port = parsed
        .port_or_known_default()
        .ok_or_else(|| anyhow!("Redirect URI must include a port: {redirect_uri}"))?;
    let expected_path = parsed.path().to_string();
    Ok((format!("{host}:{port}"), expected_path))
}

pub fn parse_callback_query(request_line: &str, expected_state: &str) -> Result<String> {
    let target = request_line
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| anyhow!("Malformed HTTP callback request"))?;
    let url = Url::parse(&format!("http://127.0.0.1{target}"))
        .with_context(|| format!("Malformed callback URL target: {target}"))?;

    let mut code: Option<String> = None;
    let mut state: Option<String> = None;
    let mut error: Option<String> = None;
    let mut error_desc: Option<String> = None;

    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "code" => code = Some(v.into_owned()),
            "state" => state = Some(v.into_owned()),
            "error" => error = Some(v.into_owned()),
            "error_description" => error_desc = Some(v.into_owned()),
            _ => {}
        }
    }

    if let Some(err) = error {
        let detail = error_desc.unwrap_or_default();
        return Err(anyhow!("OAuth authorization failed: {err} {detail}").into());
    }

    match state {
        Some(ref s) if s == expected_state => {}
        _ => return Err(anyhow!("OAuth state mismatch — aborting for CSRF safety.")),
    }

    code.filter(|c| !c.trim().is_empty())
        .ok_or_else(|| anyhow!("Callback did not include an authorization code."))
}

pub async fn wait_for_callback(redirect_uri: &str, expected_state: &str) -> Result<String> {
    let (bind_addr, expected_path) = parse_bind_addr(redirect_uri)?;
    let listener = TcpListener::bind(&bind_addr)
        .await
        .with_context(|| format!("Failed to listen for OAuth callback on {bind_addr}"))?;

    let deadline = tokio::time::sleep(Duration::from_secs(300));
    tokio::pin!(deadline);

    loop {
        let (mut socket, _) = tokio::select! {
            accepted = listener.accept() => accepted.context("Failed to accept callback connection")?,
            _ = &mut deadline => return Err(anyhow!("Timed out waiting for OAuth callback on {bind_addr} (5 minutes).")),
        };

        let mut buf = vec![0u8; 4096];
        let n = socket
            .read(&mut buf)
            .await
            .context("Failed to read callback request")?;
        if n == 0 {
            continue;
        }
        let req = String::from_utf8_lossy(&buf[..n]);
        let request_line = req.lines().next().unwrap_or_default();

        // Ignore unrelated browser requests such as /favicon.ico
        let target_path = request_line
            .split_whitespace()
            .nth(1)
            .unwrap_or("/")
            .split('?')
            .next()
            .unwrap_or("/");
        if target_path != expected_path && target_path != "/" {
            let not_found = "HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nNot Found";
            let _ = socket.write_all(not_found.as_bytes()).await;
            continue;
        }

        let result = parse_callback_query(request_line, expected_state);
        let (status, body) = match &result {
            Ok(_) => (
                "200 OK",
                "<!doctype html><html><body style='font-family:sans-serif;padding:2rem'><h2>xui authorized!</h2><p>You can close this tab and return to your terminal.</p></body></html>",
            ),
            Err(e) => (
                "400 Bad Request",
                &*format!("<!doctype html><html><body style='font-family:sans-serif;padding:2rem'><h2>Authorization failed</h2><p>{e}</p></body></html>"),
            ),
        };
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = socket.write_all(response.as_bytes()).await;
        let _ = socket.flush().await;
        return result;
    }
}

pub fn open_browser(url: &str) {
    let status = if cfg!(target_os = "macos") {
        Command::new("open").arg(url).status()
    } else if cfg!(target_os = "windows") {
        Command::new("cmd").args(["/C", "start", "", url]).status()
    } else {
        Command::new("xdg-open").arg(url).status()
    };
    if status.is_err() {
        eprintln!("Could not automatically open browser. Please open the URL above manually.");
    }
}

pub async fn exchange_code(
    client_id: &str,
    client_secret: Option<&str>,
    code: &str,
    redirect_uri: &str,
    code_verifier: &str,
) -> Result<TokenResponse> {
    let client = Client::new();
    let mut req = client.post(TOKEN_ENDPOINT).form(&[
        ("grant_type", "authorization_code"),
        ("client_id", client_id),
        ("code", code),
        ("redirect_uri", redirect_uri),
        ("code_verifier", code_verifier),
    ]);
    if let Some(secret) = client_secret {
        if !secret.trim().is_empty() {
            req = req.basic_auth(client_id, Some(secret.trim()));
        }
    }

    let resp = req
        .send()
        .await
        .context("Failed to send OAuth token exchange request")?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(anyhow!(
            "Token exchange failed (HTTP {status}): {body}"
        ));
    }
    serde_json::from_str(&body).context("Failed to parse OAuth token response")
}

pub async fn refresh_access_token(
    client_id: &str,
    client_secret: Option<&str>,
    refresh_token: &str,
) -> Result<TokenResponse> {
    let client = Client::new();
    let mut req = client.post(TOKEN_ENDPOINT).form(&[
        ("grant_type", "refresh_token"),
        ("client_id", client_id),
        ("refresh_token", refresh_token),
    ]);
    if let Some(secret) = client_secret {
        if !secret.trim().is_empty() {
            req = req.basic_auth(client_id, Some(secret.trim()));
        }
    }

    let resp = req
        .send()
        .await
        .context("Failed to send OAuth token refresh request")?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(anyhow!(
            "Token refresh failed (HTTP {status}): {body}. Run `xui auth login --oauth` again."
        ));
    }
    serde_json::from_str(&body).context("Failed to parse OAuth refresh response")
}

pub async fn fetch_me_user_id(access_token: &str) -> Result<(String, Option<String>)> {
    let client = Client::new();
    let resp = client
        .get(USERS_ME_ENDPOINT)
        .bearer_auth(access_token)
        .send()
        .await
        .context("Failed to fetch /2/users/me from X API")?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(anyhow!(
            "Failed to look up authenticated user ID (HTTP {status}): {body}"
        ));
    }
    let parsed: MeResponse =
        serde_json::from_str(&body).context("Failed to parse /2/users/me response")?;
    Ok((parsed.data.id, parsed.data.username))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_matches_rfc7636_vector() {
        // RFC 7636 Appendix B test vector
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let expected = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert_eq!(compute_s256_challenge(verifier), expected);
    }

    #[test]
    fn builds_encoded_authorize_url() {
        let url = build_authorize_url(
            "cid123",
            "http://127.0.0.1:8080/callback",
            "stateABC",
            "chalXYZ",
        )
        .expect("build url");
        let parsed = Url::parse(&url).expect("parse url");
        assert_eq!(parsed.host_str(), Some("x.com"));
        assert_eq!(parsed.path(), "/i/oauth2/authorize");
        let pairs: std::collections::HashMap<_, _> = parsed.query_pairs().into_owned().collect();
        assert_eq!(pairs.get("client_id").map(String::as_str), Some("cid123"));
        assert_eq!(
            pairs.get("code_challenge_method").map(String::as_str),
            Some("S256")
        );
        assert_eq!(pairs.get("state").map(String::as_str), Some("stateABC"));
    }

    #[test]
    fn parses_callback_code_and_rejects_bad_state() {
        let ok = parse_callback_query(
            "GET /callback?state=xyz&code=abc123 HTTP/1.1",
            "xyz",
        )
        .expect("valid callback");
        assert_eq!(ok, "abc123");

        let bad_state = parse_callback_query(
            "GET /callback?state=wrong&code=abc123 HTTP/1.1",
            "xyz",
        );
        assert!(bad_state.is_err());

        let denied = parse_callback_query(
            "GET /callback?error=access_denied&error_description=user+cancelled HTTP/1.1",
            "xyz",
        );
        assert!(denied.is_err());
    }

    #[test]
    fn parses_redirect_bind_addr() {
        let (addr, path) =
            parse_bind_addr("http://127.0.0.1:8080/callback").expect("parse bind addr");
        assert_eq!(addr, "127.0.0.1:8080");
        assert_eq!(path, "/callback");
    }
}
