use crate::provider::Post;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopupMode {
    NewPost,
    Reply { post_id: String, author: String },
    Quote { post_id: String, author: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppAction {
    None,
    RefreshFeed,
    Like { post_id: String },
    Repost { post_id: String },
    Open { url: String },
    CreatePost { text: String },
    Reply { post_id: String, text: String },
    Quote { post_id: String, text: String },
    Quit,
}

#[derive(Debug)]
pub struct App {
    pub profile: String,
    pub enable_bidi: bool,
    pub posts: Vec<Post>,
    pub selected: usize,
    pub popup: Option<PopupMode>,
    pub input: String,
    pub show_help: bool,
    pub loading: bool,
    pub status: String,
    pub error: Option<String>,
    pub should_quit: bool,
}

impl App {
    #[cfg(test)]
    pub fn new(profile: String) -> Self {
        Self::with_options(profile, true)
    }

    pub fn with_options(profile: String, enable_bidi: bool) -> Self {
        Self {
            profile,
            enable_bidi,
            posts: Vec::new(),
            selected: 0,
            popup: None,
            input: String::new(),
            show_help: false,
            loading: false,
            status: "Ready. Press ? for help.".to_string(),
            error: None,
            should_quit: false,
        }
    }

    pub fn selected_post(&self) -> Option<&Post> {
        self.posts.get(self.selected)
    }

    pub fn set_posts(&mut self, posts: Vec<Post>) {
        self.posts = posts;
        if self.posts.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.posts.len() {
            self.selected = self.posts.len() - 1;
        }
    }

    pub fn select_next(&mut self) {
        if !self.posts.is_empty() && self.selected + 1 < self.posts.len() {
            self.selected += 1;
        }
    }

    pub fn select_prev(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.error = None;
        self.status = msg.into();
    }

    pub fn set_error(&mut self, msg: impl Into<String>) {
        let text = msg.into();
        self.status = text.clone();
        self.error = Some(text);
    }

    pub fn handle_key_event(&mut self, key: KeyEvent) -> AppAction {
        if key.kind != KeyEventKind::Press {
            return AppAction::None;
        }

        if let Some(popup) = self.popup.clone() {
            return self.handle_popup_key(key.code, popup);
        }

        match key.code {
            KeyCode::Down | KeyCode::Char('j') => {
                self.select_next();
                AppAction::None
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.select_prev();
                AppAction::None
            }
            KeyCode::Char('?') => {
                self.show_help = !self.show_help;
                AppAction::None
            }
            KeyCode::Char('R') => AppAction::RefreshFeed,
            KeyCode::Char('l') => {
                if let Some(post) = self.selected_post() {
                    AppAction::Like {
                        post_id: post.id.clone(),
                    }
                } else {
                    self.set_status("No post selected.");
                    AppAction::None
                }
            }
            KeyCode::Char('t') => {
                if let Some(post) = self.selected_post() {
                    AppAction::Repost {
                        post_id: post.id.clone(),
                    }
                } else {
                    self.set_status("No post selected.");
                    AppAction::None
                }
            }
            KeyCode::Char('o') => {
                if let Some(post) = self.selected_post() {
                    let url = post
                        .media
                        .iter()
                        .find_map(|m| m.best_url().map(str::to_string))
                        .unwrap_or_else(|| {
                            format!("https://x.com/{}/status/{}", post.author.username, post.id)
                        });
                    AppAction::Open { url }
                } else {
                    self.set_status("No post selected.");
                    AppAction::None
                }
            }
            KeyCode::Char('n') => {
                self.popup = Some(PopupMode::NewPost);
                self.input.clear();
                self.set_status("Composing new post. Enter to send, Esc to cancel.");
                AppAction::None
            }
            KeyCode::Char('r') => {
                if let Some(post) = self.selected_post() {
                    self.popup = Some(PopupMode::Reply {
                        post_id: post.id.clone(),
                        author: post.author.username.clone(),
                    });
                    self.input.clear();
                    self.set_status("Composing reply. Enter to send, Esc to cancel.");
                } else {
                    self.set_status("No post selected to reply to.");
                }
                AppAction::None
            }
            KeyCode::Char('q') => {
                if let Some(post) = self.selected_post() {
                    self.popup = Some(PopupMode::Quote {
                        post_id: post.id.clone(),
                        author: post.author.username.clone(),
                    });
                    self.input.clear();
                    self.set_status("Composing quote post. Enter to send, Esc to cancel.");
                } else {
                    self.set_status("No post selected to quote.");
                }
                AppAction::None
            }
            KeyCode::Esc => {
                if self.show_help {
                    self.show_help = false;
                    AppAction::None
                } else {
                    self.should_quit = true;
                    AppAction::Quit
                }
            }
            _ => AppAction::None,
        }
    }

    fn handle_popup_key(&mut self, code: KeyCode, popup: PopupMode) -> AppAction {
        match code {
            KeyCode::Esc => {
                self.popup = None;
                self.input.clear();
                self.set_status("Cancelled.");
                AppAction::None
            }
            KeyCode::Backspace => {
                self.input.pop();
                AppAction::None
            }
            KeyCode::Enter => {
                let text = self.input.trim().to_string();
                if text.is_empty() {
                    self.set_error("Post text cannot be empty.");
                    return AppAction::None;
                }
                self.popup = None;
                self.input.clear();
                match popup {
                    PopupMode::NewPost => AppAction::CreatePost { text },
                    PopupMode::Reply { post_id, .. } => AppAction::Reply { post_id, text },
                    PopupMode::Quote { post_id, .. } => AppAction::Quote { post_id, text },
                }
            }
            KeyCode::Char(c) => {
                self.input.push(c);
                AppAction::None
            }
            _ => AppAction::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::Author;
    use crossterm::event::KeyModifiers;

    fn sample_posts() -> Vec<Post> {
        vec![
            Post {
                id: "1".to_string(),
                text: "First post".to_string(),
                author: Author {
                    id: "u1".to_string(),
                    name: "Alice".to_string(),
                    username: "alice".to_string(),
                },
                created_at: None,
                like_count: 1,
                repost_count: 0,
                reply_count: 0,
                liked: false,
                reposted: false,
                media: Vec::new(),
            },
            Post {
                id: "2".to_string(),
                text: "Second post".to_string(),
                author: Author {
                    id: "u2".to_string(),
                    name: "Bob".to_string(),
                    username: "bob".to_string(),
                },
                created_at: None,
                like_count: 5,
                repost_count: 2,
                reply_count: 1,
                liked: false,
                reposted: false,
                media: Vec::new(),
            },
        ]
    }

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn navigation_clamps_to_bounds() {
        let mut app = App::new("default".to_string());
        app.set_posts(sample_posts());

        assert_eq!(app.selected, 0);
        app.handle_key_event(key(KeyCode::Char('k')));
        assert_eq!(app.selected, 0);
        app.handle_key_event(key(KeyCode::Char('j')));
        assert_eq!(app.selected, 1);
        app.handle_key_event(key(KeyCode::Down));
        assert_eq!(app.selected, 1);
        app.handle_key_event(key(KeyCode::Up));
        assert_eq!(app.selected, 0);
    }

    #[test]
    fn action_keys_dispatch_expected_actions() {
        let mut app = App::new("default".to_string());
        app.set_posts(sample_posts());

        assert_eq!(
            app.handle_key_event(key(KeyCode::Char('l'))),
            AppAction::Like {
                post_id: "1".to_string()
            }
        );
        assert_eq!(
            app.handle_key_event(key(KeyCode::Char('t'))),
            AppAction::Repost {
                post_id: "1".to_string()
            }
        );
        assert_eq!(
            app.handle_key_event(key(KeyCode::Char('R'))),
            AppAction::RefreshFeed
        );
        assert_eq!(
            app.handle_key_event(key(KeyCode::Char('o'))),
            AppAction::Open {
                url: "https://x.com/alice/status/1".to_string()
            }
        );
    }

    #[test]
    fn popup_open_type_submit_and_cancel() {
        let mut app = App::new("default".to_string());
        app.set_posts(sample_posts());

        // Open reply popup and cancel with Esc
        app.handle_key_event(key(KeyCode::Char('r')));
        assert!(matches!(app.popup, Some(PopupMode::Reply { .. })));
        app.handle_key_event(key(KeyCode::Esc));
        assert!(app.popup.is_none());
        assert!(!app.should_quit);

        // Open quote popup, type, submit
        app.handle_key_event(key(KeyCode::Char('q')));
        for ch in "Hi!".chars() {
            app.handle_key_event(key(KeyCode::Char(ch)));
        }
        let action = app.handle_key_event(key(KeyCode::Enter));
        assert_eq!(
            action,
            AppAction::Quote {
                post_id: "1".to_string(),
                text: "Hi!".to_string(),
            }
        );
        assert!(app.popup.is_none());

        // Esc without popup quits
        assert_eq!(app.handle_key_event(key(KeyCode::Esc)), AppAction::Quit);
        assert!(app.should_quit);
    }

    #[test]
    fn help_toggle_and_esc_dismiss() {
        let mut app = App::new("default".to_string());
        assert!(!app.show_help);
        app.handle_key_event(key(KeyCode::Char('?')));
        assert!(app.show_help);
        app.handle_key_event(key(KeyCode::Esc));
        assert!(!app.show_help);
        assert!(!app.should_quit);
    }
}
