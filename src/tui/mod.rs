pub mod app;
pub mod media;
pub mod ui;

use crate::provider::XProvider;
use crate::tui::app::{App, AppAction};
use crate::tui::media::MediaCache;
use anyhow::Result;
use crossterm::event::{self, Event};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::io;
use std::time::Duration;

pub async fn run(
    provider: &dyn XProvider,
    profile: String,
    default_limit: usize,
    enable_bidi: bool,
    inline_images: bool,
) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::with_options(profile, enable_bidi);
    let mut media_cache = MediaCache::new(inline_images);
    let run_result =
        run_loop(&mut terminal, &mut app, &mut media_cache, provider, default_limit).await;

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    run_result
}

async fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    media_cache: &mut MediaCache,
    provider: &dyn XProvider,
    default_limit: usize,
) -> Result<()> {
    refresh_feed(terminal, app, media_cache, provider, default_limit).await;

    loop {
        media_cache.poll_ready();
        terminal.draw(|f| ui::draw(f, app, media_cache))?;

        if event::poll(Duration::from_millis(120))? {
            if let Event::Key(key) = event::read()? {
                let action = app.handle_key_event(key);
                match action {
                    AppAction::None => {}
                    AppAction::Quit => break,
                    AppAction::RefreshFeed => {
                        refresh_feed(terminal, app, media_cache, provider, default_limit).await;
                    }
                    AppAction::Open { url } => {
                        crate::oauth::open_browser(&url);
                        app.set_status(format!("Opened {url}"));
                    }
                    AppAction::Like { post_id } => {
                        app.loading = true;
                        terminal.draw(|f| ui::draw(f, app, media_cache))?;
                        match provider.like_post(&post_id).await {
                            Ok(()) => {
                                if let Some(p) = app.posts.iter_mut().find(|p| p.id == post_id) {
                                    if !p.liked {
                                        p.liked = true;
                                        p.like_count += 1;
                                    }
                                }
                                app.set_status(format!("Liked post {post_id}."));
                            }
                            Err(err) => app.set_error(err.to_string()),
                        }
                        app.loading = false;
                    }
                    AppAction::Repost { post_id } => {
                        app.loading = true;
                        terminal.draw(|f| ui::draw(f, app, media_cache))?;
                        match provider.repost(&post_id).await {
                            Ok(()) => {
                                if let Some(p) = app.posts.iter_mut().find(|p| p.id == post_id) {
                                    if !p.reposted {
                                        p.reposted = true;
                                        p.repost_count += 1;
                                    }
                                }
                                app.set_status(format!("Reposted {post_id}."));
                            }
                            Err(err) => app.set_error(err.to_string()),
                        }
                        app.loading = false;
                    }
                    AppAction::CreatePost { text } => {
                        app.loading = true;
                        terminal.draw(|f| ui::draw(f, app, media_cache))?;
                        match provider.create_post(&text).await {
                            Ok(created) => {
                                app.set_status(format!("Published post id:{}", created.id));
                            }
                            Err(err) => app.set_error(err.to_string()),
                        }
                        app.loading = false;
                    }
                    AppAction::Reply { post_id, text } => {
                        app.loading = true;
                        terminal.draw(|f| ui::draw(f, app, media_cache))?;
                        match provider.reply_to_post(&post_id, &text).await {
                            Ok(created) => {
                                app.set_status(format!(
                                    "Replied to {post_id} (id:{})",
                                    created.id
                                ));
                            }
                            Err(err) => app.set_error(err.to_string()),
                        }
                        app.loading = false;
                    }
                    AppAction::Quote { post_id, text } => {
                        app.loading = true;
                        terminal.draw(|f| ui::draw(f, app, media_cache))?;
                        match provider.quote_post(&post_id, &text).await {
                            Ok(created) => {
                                app.set_status(format!(
                                    "Quoted {post_id} (id:{})",
                                    created.id
                                ));
                            }
                            Err(err) => app.set_error(err.to_string()),
                        }
                        app.loading = false;
                    }
                }
            }
        }
    }

    Ok(())
}

async fn refresh_feed(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    media_cache: &mut MediaCache,
    provider: &dyn XProvider,
    limit: usize,
) {
    app.loading = true;
    app.set_status("Loading home feed...");
    let _ = terminal.draw(|f| ui::draw(f, app, media_cache));
    match provider.get_home_feed(limit, None).await {
        Ok(page) => {
            let count = page.posts.len();
            app.set_posts(page.posts);
            app.set_status(format!("Loaded {count} posts. Press ? for help."));
        }
        Err(err) => {
            app.set_error(err.to_string());
        }
    }
    app.loading = false;
}
