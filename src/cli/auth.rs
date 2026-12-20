use crate::cli::AuthCommands;
use crate::oauth;
use crate::secrets::{
    format_key, is_token_expired, SecretStore, KEY_ACCESS_TOKEN, KEY_BEARER_TOKEN, KEY_CLIENT_ID,
    KEY_CLIENT_SECRET, KEY_EXPIRES_AT, KEY_REFRESH_TOKEN, KEY_USER_ID,
};
use anyhow::{anyhow, Context, Result};
use std::io::{self, Write};

fn prompt(label: &str) -> Result<String> {
    print!("{label}");
    io::stdout().flush().context("Failed to flush stdout")?;
    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .context("Failed to read input from stdin")?;
    Ok(input.trim().to_string())
}

pub async fn handle_auth(profile: &str, action: AuthCommands) -> Result<()> {
    match action {
        AuthCommands::Login {
            oauth: use_oauth,
            client_id,
            client_secret,
            redirect_uri,
            access_token,
            user_id,
            bearer_token,
        } => {
            if use_oauth {
                return handle_oauth_login(profile, client_id, client_secret, &redirect_uri).await;
            }
            handle_manual_login(profile, access_token, user_id, bearer_token)
        }
        AuthCommands::Status => {
            let has_access = SecretStore::get(profile, KEY_ACCESS_TOKEN)?.is_some();
            let has_refresh = SecretStore::get(profile, KEY_REFRESH_TOKEN)?.is_some();
            let expires_at = SecretStore::get(profile, KEY_EXPIRES_AT)?;
            let has_client_id = SecretStore::get(profile, KEY_CLIENT_ID)?.is_some();
            let has_client_secret = SecretStore::get(profile, KEY_CLIENT_SECRET)?.is_some();
            let has_user = SecretStore::get(profile, KEY_USER_ID)?.is_some();
            let has_bearer = SecretStore::get(profile, KEY_BEARER_TOKEN)?.is_some();

            println!("Profile: {profile}");
            println!(
                "  {} : {}",
                format_key(profile, KEY_ACCESS_TOKEN),
                if has_access { "present" } else { "missing" }
            );
            println!(
                "  {} : {}",
                format_key(profile, KEY_REFRESH_TOKEN),
                if has_refresh {
                    "present (auto-refresh enabled)"
                } else {
                    "not set"
                }
            );
            if let Some(exp) = expires_at.as_deref() {
                let now = oauth::now_epoch_secs();
                let status = if is_token_expired(Some(exp), now, 60) {
                    "expired (will auto-refresh on next request)"
                } else if let Ok(ts) = exp.trim().parse::<u64>() {
                    let mins = ts.saturating_sub(now) / 60;
                    println!(
                        "  {} : valid (~{mins}m remaining)",
                        format_key(profile, KEY_EXPIRES_AT)
                    );
                    ""
                } else {
                    "unknown"
                };
                if !status.is_empty() {
                    println!("  {} : {status}", format_key(profile, KEY_EXPIRES_AT));
                }
            }
            println!(
                "  {} : {}",
                format_key(profile, KEY_USER_ID),
                if has_user { "present" } else { "missing" }
            );
            println!(
                "  {} : {}",
                format_key(profile, KEY_CLIENT_ID),
                if has_client_id { "present" } else { "not set" }
            );
            println!(
                "  {} : {}",
                format_key(profile, KEY_CLIENT_SECRET),
                if has_client_secret {
                    "present"
                } else {
                    "not set (optional)"
                }
            );
            println!(
                "  {} : {}",
                format_key(profile, KEY_BEARER_TOKEN),
                if has_bearer {
                    "present"
                } else {
                    "not set (optional)"
                }
            );
            Ok(())
        }
        AuthCommands::Logout => {
            let removed = SecretStore::clear_credentials(profile)?;
            println!(
                "Removed {removed} credential entr{} from OS Keychain for profile '{profile}'.",
                if removed == 1 { "y" } else { "ies" }
            );
            Ok(())
        }
    }
}

async fn handle_oauth_login(
    profile: &str,
    client_id: Option<String>,
    client_secret: Option<String>,
    redirect_uri: &str,
) -> Result<()> {
    let cid = match client_id {
        Some(c) => c.trim().to_string(),
        None => {
            let saved = SecretStore::get(profile, KEY_CLIENT_ID)?.unwrap_or_default();
            if !saved.is_empty() {
                let entered = prompt(&format!(
                    "OAuth 2.0 Client ID (press Enter to reuse saved): "
                ))?;
                if entered.is_empty() {
                    saved
                } else {
                    entered
                }
            } else {
                prompt("OAuth 2.0 Client ID: ")?
            }
        }
    };
    if cid.is_empty() {
        return Err(anyhow!("Client ID cannot be empty."));
    }

    let csecret = match client_secret {
        Some(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Some(_) => None,
        None => {
            let entered = prompt(
                "OAuth 2.0 Client Secret (required for Web/Confidential apps, Enter to skip): ",
            )?;
            if entered.is_empty() {
                None
            } else {
                Some(entered)
            }
        }
    };

    let pkce = oauth::generate_pkce_pair()?;
    let state = oauth::random_token(16)?;
    let auth_url = oauth::build_authorize_url(&cid, redirect_uri, &state, &pkce.challenge)?;

    println!("\nStarting local OAuth callback listener on {redirect_uri} ...");
    println!("Make sure this exact URI is registered in your app at https://console.x.com\n");
    println!("Opening browser to authorize xui:\n  {auth_url}\n");

    let wait_handle = tokio::spawn({
        let uri = redirect_uri.to_string();
        let expected_state = state.clone();
        async move { oauth::wait_for_callback(&uri, &expected_state).await }
    });

    oauth::open_browser(&auth_url);

    let code = wait_handle
        .await
        .context("OAuth callback listener task panicked")??;

    println!("Authorization code received. Exchanging for tokens...");
    let tokens =
        oauth::exchange_code(&cid, csecret.as_deref(), &code, redirect_uri, &pkce.verifier)
            .await?;

    let expires_at = tokens
        .expires_in
        .map(|secs| oauth::now_epoch_secs().saturating_add(secs));

    println!("Looking up your X user ID via /2/users/me...");
    let (uid, username) = oauth::fetch_me_user_id(&tokens.access_token).await?;

    SecretStore::save_oauth_credentials(
        profile,
        &cid,
        csecret.as_deref(),
        &tokens.access_token,
        tokens.refresh_token.as_deref(),
        expires_at,
        &uid,
    )?;

    let handle_str = username
        .map(|u| format!("@{u} "))
        .unwrap_or_default();
    println!(
        "Authenticated as {handle_str}(id: {uid}). Credentials saved to OS Keychain for profile '{profile}'."
    );
    if tokens.refresh_token.is_some() {
        println!("Refresh token stored — xui will automatically renew expired access tokens.");
    }
    Ok(())
}

fn handle_manual_login(
    profile: &str,
    access_token: Option<String>,
    user_id: Option<String>,
    bearer_token: Option<String>,
) -> Result<()> {
    let token = match access_token {
        Some(t) => t.trim().to_string(),
        None => prompt("OAuth 2.0 User Access Token: ")?,
    };
    if token.is_empty() {
        return Err(anyhow!("Access token cannot be empty."));
    }

    let uid = match user_id {
        Some(u) => u.trim().to_string(),
        None => prompt("X User ID (numeric): ")?,
    };
    if uid.is_empty() {
        return Err(anyhow!("User ID cannot be empty."));
    }

    let bearer = match bearer_token {
        Some(b) if !b.trim().is_empty() => Some(b.trim().to_string()),
        Some(_) => None,
        None => {
            let entered = prompt("App Bearer Token (optional, press Enter to skip): ")?;
            if entered.is_empty() {
                None
            } else {
                Some(entered)
            }
        }
    };

    SecretStore::save_credentials(profile, &token, &uid, bearer.as_deref())?;
    println!("Stored credentials in OS Keychain for profile '{profile}'.");
    Ok(())
}
