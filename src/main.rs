mod cli;
mod config;
mod oauth;
mod provider;
mod secrets;
mod text;
mod tui;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands};
use config::Config;
use provider::official::OfficialXApiProvider;
use secrets::{is_token_expired, SecretStore, KEY_ACCESS_TOKEN, KEY_EXPIRES_AT, KEY_REFRESH_TOKEN};

async fn build_provider(profile: &str) -> Result<OfficialXApiProvider> {
    let mut creds = SecretStore::load_credentials(profile)?;
    let exp_str = creds.expires_at.map(|e| e.to_string());

    if is_token_expired(exp_str.as_deref(), oauth::now_epoch_secs(), 60) {
        if let (Some(client_id), Some(refresh_token)) =
            (creds.client_id.as_deref(), creds.refresh_token.as_deref())
        {
            let refreshed = oauth::refresh_access_token(
                client_id,
                creds.client_secret.as_deref(),
                refresh_token,
            )
            .await?;

            SecretStore::set(profile, KEY_ACCESS_TOKEN, &refreshed.access_token)?;
            creds.access_token = refreshed.access_token;

            if let Some(new_refresh) = refreshed.refresh_token {
                SecretStore::set(profile, KEY_REFRESH_TOKEN, &new_refresh)?;
                creds.refresh_token = Some(new_refresh);
            }
            if let Some(secs) = refreshed.expires_in {
                let new_exp = oauth::now_epoch_secs().saturating_add(secs);
                SecretStore::set(profile, KEY_EXPIRES_AT, &new_exp.to_string())?;
                creds.expires_at = Some(new_exp);
            }
        }
    }

    OfficialXApiProvider::from_credentials(creds)
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let cfg = Config::load()?;

    match cli.command {
        None => {
            let provider = build_provider(&cfg.active_profile).await?;
            tui::run(
                &provider,
                cfg.active_profile,
                cfg.default_limit,
                cfg.bidi,
                cfg.inline_images,
            )
            .await
        }
        Some(Commands::Auth { action }) => cli::auth::handle_auth(&cfg.active_profile, action).await,
        Some(Commands::Completions { shell }) => {
            cli::completions::handle_completions(shell);
            Ok(())
        }
        Some(Commands::Feed { limit, json }) => {
            let provider = build_provider(&cfg.active_profile).await?;
            cli::feed::handle_feed(
                &provider,
                limit.unwrap_or(cfg.default_limit),
                json,
                cfg.bidi,
            )
            .await
        }
        Some(Commands::Post { text }) => {
            let provider = build_provider(&cfg.active_profile).await?;
            cli::post::handle_post(&provider, &text).await
        }
        Some(Commands::Reply { post_id, text }) => {
            let provider = build_provider(&cfg.active_profile).await?;
            cli::interactions::handle_reply(&provider, &post_id, &text).await
        }
        Some(Commands::Like { post_id }) => {
            let provider = build_provider(&cfg.active_profile).await?;
            cli::interactions::handle_like(&provider, &post_id).await
        }
        Some(Commands::Repost { post_id }) => {
            let provider = build_provider(&cfg.active_profile).await?;
            cli::interactions::handle_repost(&provider, &post_id).await
        }
        Some(Commands::Quote { post_id, text }) => {
            let provider = build_provider(&cfg.active_profile).await?;
            cli::interactions::handle_quote(&provider, &post_id, &text).await
        }
    }
}
