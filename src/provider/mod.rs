pub mod official;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Author {
    pub id: String,
    pub name: String,
    pub username: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Photo,
    Video,
    AnimatedGif,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MediaAttachment {
    pub media_key: String,
    pub kind: MediaKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview_image_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alt_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
}

impl MediaAttachment {
    /// Returns the best directly viewable URL (video MP4 / photo URL / preview thumbnail).
    pub fn best_url(&self) -> Option<&str> {
        self.url.as_deref().or(self.preview_image_url.as_deref())
    }

    /// Returns the best static image URL for inline thumbnail previews
    /// (`preview_image_url` for videos/GIFs, `url` for photos).
    pub fn thumbnail_url(&self) -> Option<&str> {
        match self.kind {
            MediaKind::Photo => self.url.as_deref().or(self.preview_image_url.as_deref()),
            MediaKind::Video | MediaKind::AnimatedGif | MediaKind::Unknown => {
                self.preview_image_url.as_deref().or(self.url.as_deref())
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Post {
    pub id: String,
    pub text: String,
    pub author: Author,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(default)]
    pub like_count: u64,
    #[serde(default)]
    pub repost_count: u64,
    #[serde(default)]
    pub reply_count: u64,
    #[serde(default)]
    pub liked: bool,
    #[serde(default)]
    pub reposted: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<MediaAttachment>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FeedPage {
    pub posts: Vec<Post>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_token: Option<String>,
}

/// Backend adapter trait allowing CLI and TUI layers to remain independent of transport.
pub trait XProvider: Send + Sync {
    fn get_home_feed<'a>(
        &'a self,
        limit: usize,
        pagination_token: Option<&'a str>,
    ) -> BoxFuture<'a, Result<FeedPage>>;

    fn create_post<'a>(&'a self, text: &'a str) -> BoxFuture<'a, Result<Post>>;

    fn reply_to_post<'a>(
        &'a self,
        post_id: &'a str,
        text: &'a str,
    ) -> BoxFuture<'a, Result<Post>>;

    fn like_post<'a>(&'a self, post_id: &'a str) -> BoxFuture<'a, Result<()>>;

    fn repost<'a>(&'a self, post_id: &'a str) -> BoxFuture<'a, Result<()>>;

    fn quote_post<'a>(
        &'a self,
        post_id: &'a str,
        text: &'a str,
    ) -> BoxFuture<'a, Result<Post>>;
}

#[cfg(test)]
pub mod mock {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Default)]
    pub struct MockState {
        pub feed_posts: Vec<Post>,
        pub created_posts: Vec<String>,
        pub replies: Vec<(String, String)>,
        pub liked_ids: Vec<String>,
        pub reposted_ids: Vec<String>,
        pub quotes: Vec<(String, String)>,
    }

    #[derive(Clone, Default)]
    pub struct MockXProvider {
        pub state: Arc<Mutex<MockState>>,
    }

    impl MockXProvider {
        pub fn with_sample_feed() -> Self {
            let posts = vec![
                Post {
                    id: "1001".to_string(),
                    text: "Hello from xui mock feed!".to_string(),
                    author: Author {
                        id: "u1".to_string(),
                        name: "Ada Lovelace".to_string(),
                        username: "ada".to_string(),
                    },
                    created_at: Some("2026-12-19T00:00:00Z".to_string()),
                    like_count: 10,
                    repost_count: 2,
                    reply_count: 1,
                    liked: false,
                    reposted: false,
                    media: vec![
                        MediaAttachment {
                            media_key: "3_1001".to_string(),
                            kind: MediaKind::Photo,
                            url: Some("https://pbs.twimg.com/media/example.jpg".to_string()),
                            preview_image_url: None,
                            alt_text: Some("Terminal screenshot".to_string()),
                            width: Some(1280),
                            height: Some(720),
                            duration_ms: None,
                        },
                    ],
                },
                Post {
                    id: "1002".to_string(),
                    text: "Rust makes fast terminal UIs a joy.".to_string(),
                    author: Author {
                        id: "u2".to_string(),
                        name: "Rustacean".to_string(),
                        username: "rustlang".to_string(),
                    },
                    created_at: Some("2026-12-19T01:00:00Z".to_string()),
                    like_count: 99,
                    repost_count: 15,
                    reply_count: 4,
                    liked: false,
                    reposted: false,
                    media: Vec::new(),
                },
            ];
            let provider = Self::default();
            provider.state.lock().unwrap().feed_posts = posts;
            provider
        }
    }

    impl XProvider for MockXProvider {
        fn get_home_feed<'a>(
            &'a self,
            limit: usize,
            _pagination_token: Option<&'a str>,
        ) -> BoxFuture<'a, Result<FeedPage>> {
            Box::pin(async move {
                let state = self.state.lock().unwrap();
                let posts = state.feed_posts.iter().take(limit).cloned().collect();
                Ok(FeedPage {
                    posts,
                    next_token: None,
                })
            })
        }

        fn create_post<'a>(&'a self, text: &'a str) -> BoxFuture<'a, Result<Post>> {
            Box::pin(async move {
                let mut state = self.state.lock().unwrap();
                state.created_posts.push(text.to_string());
                let id = format!("new-{}", state.created_posts.len());
                Ok(Post {
                    id,
                    text: text.to_string(),
                    author: Author {
                        id: "me".to_string(),
                        name: "Me".to_string(),
                        username: "me".to_string(),
                    },
                    created_at: None,
                    like_count: 0,
                    repost_count: 0,
                    reply_count: 0,
                    liked: false,
                    reposted: false,
                    media: Vec::new(),
                })
            })
        }

        fn reply_to_post<'a>(
            &'a self,
            post_id: &'a str,
            text: &'a str,
        ) -> BoxFuture<'a, Result<Post>> {
            Box::pin(async move {
                let mut state = self.state.lock().unwrap();
                state.replies.push((post_id.to_string(), text.to_string()));
                Ok(Post {
                    id: format!("reply-{post_id}"),
                    text: text.to_string(),
                    author: Author {
                        id: "me".to_string(),
                        name: "Me".to_string(),
                        username: "me".to_string(),
                    },
                    created_at: None,
                    like_count: 0,
                    repost_count: 0,
                    reply_count: 0,
                    liked: false,
                    reposted: false,
                    media: Vec::new(),
                })
            })
        }

        fn like_post<'a>(&'a self, post_id: &'a str) -> BoxFuture<'a, Result<()>> {
            Box::pin(async move {
                let mut state = self.state.lock().unwrap();
                state.liked_ids.push(post_id.to_string());
                if let Some(p) = state.feed_posts.iter_mut().find(|p| p.id == post_id) {
                    p.liked = true;
                    p.like_count += 1;
                }
                Ok(())
            })
        }

        fn repost<'a>(&'a self, post_id: &'a str) -> BoxFuture<'a, Result<()>> {
            Box::pin(async move {
                let mut state = self.state.lock().unwrap();
                state.reposted_ids.push(post_id.to_string());
                if let Some(p) = state.feed_posts.iter_mut().find(|p| p.id == post_id) {
                    p.reposted = true;
                    p.repost_count += 1;
                }
                Ok(())
            })
        }

        fn quote_post<'a>(
            &'a self,
            post_id: &'a str,
            text: &'a str,
        ) -> BoxFuture<'a, Result<Post>> {
            Box::pin(async move {
                let mut state = self.state.lock().unwrap();
                state.quotes.push((post_id.to_string(), text.to_string()));
                Ok(Post {
                    id: format!("quote-{post_id}"),
                    text: text.to_string(),
                    author: Author {
                        id: "me".to_string(),
                        name: "Me".to_string(),
                        username: "me".to_string(),
                    },
                    created_at: None,
                    like_count: 0,
                    repost_count: 0,
                    reply_count: 0,
                    liked: false,
                    reposted: false,
                    media: Vec::new(),
                })
            })
        }
    }

    #[test]
    fn domain_structs_serialize_json_roundtrip() {
        let provider = MockXProvider::with_sample_feed();
        let page = FeedPage {
            posts: provider.state.lock().unwrap().feed_posts.clone(),
            next_token: Some("cursor-123".to_string()),
        };
        let json = serde_json::to_string_pretty(&page).expect("serialize FeedPage");
        let parsed: FeedPage = serde_json::from_str(&json).expect("deserialize FeedPage");
        assert_eq!(parsed, page);
    }
}
