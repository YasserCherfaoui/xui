mod cli;
mod config;
mod provider;
mod secrets;
mod tui;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands};
use config::Config;
use provider::official::OfficialXApiProvider;
use secrets::SecretStore;

fn build_provider(profile: &str) -> Result<OfficialXApiProvider> {
    let creds = SecretStore::load_credentials(profile)?;
    OfficialXApiProvider::from_credentials(creds)
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let cfg = Config::load()?;

    match cli.command {
        None => {
            let provider = build_provider(&cfg.active_profile)?;
            tui::run(&provider, cfg.active_profile, cfg.default_limit).await
        }
        Some(Commands::Auth { action }) => cli::auth::handle_auth(&cfg.active_profile, action),
        Some(Commands::Completions { shell }) => {
            cli::completions::handle_completions(shell);
            Ok(())
        }
        Some(Commands::Feed { limit, json }) => {
            let provider = build_provider(&cfg.active_profile)?;
            cli::feed::handle_feed(&provider, limit.unwrap_or(cfg.default_limit), json).await
        }
        Some(Commands::Post { text }) => {
            let provider = build_provider(&cfg.active_profile)?;
            cli::post::handle_post(&provider, &text).await
        }
        Some(Commands::Reply { post_id, text }) => {
            let provider = build_provider(&cfg.active_profile)?;
            cli::interactions::handle_reply(&provider, &post_id, &text).await
        }
        Some(Commands::Like { post_id }) => {
            let provider = build_provider(&cfg.active_profile)?;
            cli::interactions::handle_like(&provider, &post_id).await
        }
        Some(Commands::Repost { post_id }) => {
            let provider = build_provider(&cfg.active_profile)?;
            cli::interactions::handle_repost(&provider, &post_id).await
        }
        Some(Commands::Quote { post_id, text }) => {
            let provider = build_provider(&cfg.active_profile)?;
            cli::interactions::handle_quote(&provider, &post_id, &text).await
        }
    }
}
