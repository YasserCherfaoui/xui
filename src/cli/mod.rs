pub mod auth;
pub mod completions;
pub mod feed;
pub mod interactions;
pub mod post;

use clap::{Parser, Subcommand};
use clap_complete::Shell;

#[derive(Debug, Parser)]
#[command(
    name = "xui",
    version,
    about = "Fast, low-footprint hybrid CLI + TUI terminal client for X (Twitter)",
    long_about = "Run `xui` with no arguments to launch the interactive TUI, or pass a subcommand for fast CLI operations."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Manage X API credentials in the OS Keychain
    Auth {
        #[command(subcommand)]
        action: AuthCommands,
    },
    /// Fetch the home timeline
    Feed {
        /// Maximum number of posts to retrieve
        #[arg(long)]
        limit: Option<usize>,
        /// Output feed as JSON
        #[arg(long)]
        json: bool,
    },
    /// Publish a new post
    Post {
        /// Text content of the post
        text: String,
    },
    /// Reply to an existing post
    Reply {
        /// ID of the post to reply to
        post_id: String,
        /// Reply text
        text: String,
    },
    /// Like a post
    Like {
        /// ID of the post to like
        post_id: String,
    },
    /// Repost (retweet) a post
    Repost {
        /// ID of the post to repost
        post_id: String,
    },
    /// Create a quote post
    Quote {
        /// ID of the post to quote
        post_id: String,
        /// Quote commentary text
        text: String,
    },
    /// Generate shell completion scripts
    Completions {
        /// Target shell (bash, zsh, fish, powershell)
        shell: Shell,
    },
}

#[derive(Debug, Subcommand)]
pub enum AuthCommands {
    /// Store X API credentials in the OS Keychain (use --oauth for interactive browser login)
    Login {
        /// Run interactive OAuth 2.0 PKCE browser flow and store refresh token automatically
        #[arg(long)]
        oauth: bool,
        /// OAuth 2.0 Client ID (used with --oauth; prompted interactively if omitted)
        #[arg(long)]
        client_id: Option<String>,
        /// Optional OAuth 2.0 Client Secret (for confidential Web/Automated apps)
        #[arg(long)]
        client_secret: Option<String>,
        /// Callback / Redirect URI registered in console.x.com
        #[arg(long, default_value = crate::oauth::DEFAULT_REDIRECT_URI)]
        redirect_uri: String,
        /// OAuth 2.0 user access token for manual login (prompted interactively if omitted)
        #[arg(long)]
        access_token: Option<String>,
        /// Numeric X user ID for manual login (prompted interactively if omitted)
        #[arg(long)]
        user_id: Option<String>,
        /// Optional app-only bearer token
        #[arg(long)]
        bearer_token: Option<String>,
    },
    /// Check stored credential status for the active profile
    Status,
    /// Remove stored credentials from the OS Keychain
    Logout,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_no_args_as_tui_mode() {
        let cli = Cli::try_parse_from(["xui"]).expect("parse no args");
        assert!(cli.command.is_none());
    }

    #[test]
    fn parses_auth_commands() {
        let login = Cli::try_parse_from([
            "xui",
            "auth",
            "login",
            "--access-token",
            "tok",
            "--user-id",
            "123",
        ])
        .expect("parse auth login");
        assert!(matches!(
            login.command,
            Some(Commands::Auth {
                action: AuthCommands::Login { .. }
            })
        ));

        let oauth = Cli::try_parse_from([
            "xui",
            "auth",
            "login",
            "--oauth",
            "--client-id",
            "cid123",
        ])
        .expect("parse auth login --oauth");
        assert!(matches!(
            oauth.command,
            Some(Commands::Auth {
                action: AuthCommands::Login { oauth: true, client_id: Some(cid), .. }
            }) if cid == "cid123"
        ));

        let status = Cli::try_parse_from(["xui", "auth", "status"]).expect("parse auth status");
        assert!(matches!(
            status.command,
            Some(Commands::Auth {
                action: AuthCommands::Status
            })
        ));

        let logout = Cli::try_parse_from(["xui", "auth", "logout"]).expect("parse auth logout");
        assert!(matches!(
            logout.command,
            Some(Commands::Auth {
                action: AuthCommands::Logout
            })
        ));
    }

    #[test]
    fn parses_feed_post_and_interactions() {
        let feed = Cli::try_parse_from(["xui", "feed", "--limit", "15", "--json"])
            .expect("parse feed");
        match feed.command {
            Some(Commands::Feed { limit, json }) => {
                assert_eq!(limit, Some(15));
                assert!(json);
            }
            _ => panic!("expected Feed command"),
        }

        let post = Cli::try_parse_from(["xui", "post", "Hello world"]).expect("parse post");
        assert!(matches!(post.command, Some(Commands::Post { text }) if text == "Hello world"));

        let reply =
            Cli::try_parse_from(["xui", "reply", "1001", "Nice!"]).expect("parse reply");
        assert!(matches!(
            reply.command,
            Some(Commands::Reply { post_id, text }) if post_id == "1001" && text == "Nice!"
        ));

        let like = Cli::try_parse_from(["xui", "like", "1001"]).expect("parse like");
        assert!(matches!(like.command, Some(Commands::Like { post_id }) if post_id == "1001"));

        let repost = Cli::try_parse_from(["xui", "repost", "1001"]).expect("parse repost");
        assert!(matches!(repost.command, Some(Commands::Repost { post_id }) if post_id == "1001"));

        let quote = Cli::try_parse_from(["xui", "quote", "1001", "Great point"])
            .expect("parse quote");
        assert!(matches!(
            quote.command,
            Some(Commands::Quote { post_id, text }) if post_id == "1001" && text == "Great point"
        ));
    }

    #[test]
    fn parses_completions_command() {
        for shell in ["bash", "zsh", "fish", "powershell"] {
            let cli = Cli::try_parse_from(["xui", "completions", shell])
                .expect("parse completions");
            assert!(matches!(cli.command, Some(Commands::Completions { .. })));
        }
    }
}
