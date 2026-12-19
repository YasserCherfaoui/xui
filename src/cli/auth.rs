use crate::cli::AuthCommands;
use crate::secrets::{
    format_key, SecretStore, KEY_ACCESS_TOKEN, KEY_BEARER_TOKEN, KEY_USER_ID,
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

pub fn handle_auth(profile: &str, action: AuthCommands) -> Result<()> {
    match action {
        AuthCommands::Login {
            access_token,
            user_id,
            bearer_token,
        } => {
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
        AuthCommands::Status => {
            let has_access = SecretStore::get(profile, KEY_ACCESS_TOKEN)?.is_some();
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
                format_key(profile, KEY_USER_ID),
                if has_user { "present" } else { "missing" }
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
