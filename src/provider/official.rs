use crate::provider::{Author, BoxFuture, FeedPage, MediaAttachment, MediaKind, Post, XProvider};
use crate::secrets::Credentials;
use anyhow::{anyhow, Context, Result};
use reqwest::{Client, Response, StatusCode};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;

pub const DEFAULT_API_BASE: &str = "https://api.x.com";

pub struct OfficialXApiProvider {
    client: Client,
    base_url: String,
    access_token: String,
    user_id: String,
    #[allow(dead_code)]
    bearer_token: Option<String>,
}

impl OfficialXApiProvider {
    pub fn from_credentials(creds: Credentials) -> Result<Self> {
        let client = Client::builder()
            .user_agent(concat!("xui/", env!("CARGO_PKG_VERSION")))
            .build()
            .context("Failed to construct HTTP client")?;
        Ok(Self {
            client,
            base_url: DEFAULT_API_BASE.to_string(),
            access_token: creds.access_token,
            user_id: creds.user_id,
            bearer_token: creds.bearer_token,
        })
    }

    async fn check_status(resp: Response) -> Result<Response> {
        let status = resp.status();
        if status.is_success() {
            return Ok(resp);
        }

        let retry_after = resp
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let rate_reset = resp
            .headers()
            .get("x-rate-limit-reset")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let body = resp.text().await.unwrap_or_default();

        match status {
            StatusCode::UNAUTHORIZED => Err(anyhow!(
                "Authentication failed (HTTP 401): Check your X API token with `xui auth login`. {body}"
            )),
            StatusCode::FORBIDDEN => Err(anyhow!(
                "Access forbidden (HTTP 403): Ensure your X API app has the required OAuth 2.0 scopes. {body}"
            )),
            StatusCode::PAYMENT_REQUIRED => Err(anyhow!(
                "X API credits depleted (HTTP 402): Add credits or upgrade your plan at https://console.x.com."
            )),
            StatusCode::TOO_MANY_REQUESTS => {
                let hint = if let Some(sec) = retry_after {
                    format!(" Retry after {sec}s.")
                } else if let Some(ts) = rate_reset {
                    format!(" Rate limit resets at epoch {ts}.")
                } else {
                    String::new()
                };
                Err(anyhow!(
                    "Rate limit exceeded (HTTP 429).{hint} Please wait before retrying."
                ))
            }
            _ => Err(anyhow!("X API request failed (HTTP {status}): {body}")),
        }
    }

    async fn post_tweet(&self, payload: serde_json::Value) -> Result<Post> {
        let url = format!("{}/2/tweets", self.base_url);
        let resp = self
            .client
            .post(&url)
            .bearer_auth(&self.access_token)
            .json(&payload)
            .send()
            .await
            .context("Failed to send request to X API")?;
        let resp = Self::check_status(resp).await?;
        let parsed: CreateTweetResponse = resp
            .json()
            .await
            .context("Failed to parse X API tweet response")?;

        Ok(Post {
            id: parsed.data.id,
            text: parsed.data.text,
            author: Author {
                id: self.user_id.clone(),
                name: "You".to_string(),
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
    }
}

impl XProvider for OfficialXApiProvider {
    fn get_home_feed<'a>(
        &'a self,
        limit: usize,
        pagination_token: Option<&'a str>,
    ) -> BoxFuture<'a, Result<FeedPage>> {
        Box::pin(async move {
            let max_results = limit.clamp(5, 100);
            let url = format!(
                "{}/2/users/{}/timelines/reverse_chronological",
                self.base_url, self.user_id
            );

            let mut req = self
                .client
                .get(&url)
                .bearer_auth(&self.access_token)
                .query(&[
                    ("max_results", max_results.to_string()),
                    (
                        "tweet.fields",
                        "created_at,public_metrics,author_id,attachments".to_string(),
                    ),
                    ("expansions", "author_id,attachments.media_keys".to_string()),
                    ("user.fields", "name,username".to_string()),
                    (
                        "media.fields",
                        "type,url,preview_image_url,alt_text,variants,width,height,duration_ms"
                            .to_string(),
                    ),
                ]);

            if let Some(token) = pagination_token {
                req = req.query(&[("pagination_token", token)]);
            }

            let resp = req
                .send()
                .await
                .context("Failed to fetch home timeline from X API")?;
            let resp = Self::check_status(resp).await?;
            let parsed: TimelineResponse = resp
                .json()
                .await
                .context("Failed to parse X API timeline response")?;

            let includes = parsed.includes;
            let users_by_id: HashMap<String, ApiUser> = includes
                .as_ref()
                .and_then(|inc| inc.users.as_ref())
                .map(|users| {
                    users
                        .iter()
                        .map(|u| (u.id.clone(), u.clone()))
                        .collect()
                })
                .unwrap_or_default();
            let media_by_key: HashMap<String, ApiMedia> = includes
                .as_ref()
                .and_then(|inc| inc.media.as_ref())
                .map(|items| {
                    items
                        .iter()
                        .map(|m| (m.media_key.clone(), m.clone()))
                        .collect()
                })
                .unwrap_or_default();

            let posts = parsed
                .data
                .unwrap_or_default()
                .into_iter()
                .map(|t| {
                    let author_id = t.author_id.unwrap_or_default();
                    let author = users_by_id
                        .get(&author_id)
                        .map(|u| Author {
                            id: u.id.clone(),
                            name: u.name.clone(),
                            username: u.username.clone(),
                        })
                        .unwrap_or_else(|| Author {
                            id: author_id.clone(),
                            name: "Unknown".to_string(),
                            username: if author_id.is_empty() {
                                "unknown".to_string()
                            } else {
                                author_id
                            },
                        });
                    let media = t
                        .attachments
                        .and_then(|a| a.media_keys)
                        .unwrap_or_default()
                        .into_iter()
                        .filter_map(|key| media_by_key.get(&key).map(api_media_to_domain))
                        .collect();
                    let metrics = t.public_metrics.unwrap_or_default();
                    Post {
                        id: t.id,
                        text: t.text,
                        author,
                        created_at: t.created_at,
                        like_count: metrics.like_count,
                        repost_count: metrics.retweet_count,
                        reply_count: metrics.reply_count,
                        liked: false,
                        reposted: false,
                        media,
                    }
                })
                .collect();

            Ok(FeedPage {
                posts,
                next_token: parsed.meta.and_then(|m| m.next_token),
            })
        })
    }

    fn create_post<'a>(&'a self, text: &'a str) -> BoxFuture<'a, Result<Post>> {
        Box::pin(async move { self.post_tweet(json!({ "text": text })).await })
    }

    fn reply_to_post<'a>(
        &'a self,
        post_id: &'a str,
        text: &'a str,
    ) -> BoxFuture<'a, Result<Post>> {
        Box::pin(async move {
            self.post_tweet(json!({
                "text": text,
                "reply": { "in_reply_to_tweet_id": post_id }
            }))
            .await
        })
    }

    fn like_post<'a>(&'a self, post_id: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let url = format!("{}/2/users/{}/likes", self.base_url, self.user_id);
            let resp = self
                .client
                .post(&url)
                .bearer_auth(&self.access_token)
                .json(&json!({ "tweet_id": post_id }))
                .send()
                .await
                .context("Failed to send like request to X API")?;
            Self::check_status(resp).await?;
            Ok(())
        })
    }

    fn repost<'a>(&'a self, post_id: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let url = format!("{}/2/users/{}/retweets", self.base_url, self.user_id);
            let resp = self
                .client
                .post(&url)
                .bearer_auth(&self.access_token)
                .json(&json!({ "tweet_id": post_id }))
                .send()
                .await
                .context("Failed to send repost request to X API")?;
            Self::check_status(resp).await?;
            Ok(())
        })
    }

    fn quote_post<'a>(
        &'a self,
        post_id: &'a str,
        text: &'a str,
    ) -> BoxFuture<'a, Result<Post>> {
        Box::pin(async move {
            self.post_tweet(json!({
                "text": text,
                "quote_tweet_id": post_id
            }))
            .await
        })
    }
}

fn api_media_to_domain(m: &ApiMedia) -> MediaAttachment {
    let kind = match m.media_type.as_deref() {
        Some("photo") => MediaKind::Photo,
        Some("video") => MediaKind::Video,
        Some("animated_gif") => MediaKind::AnimatedGif,
        _ => MediaKind::Unknown,
    };

    let best_variant_url = m
        .variants
        .as_ref()
        .and_then(|vars| {
            vars.iter()
                .filter(|v| v.content_type.as_deref() == Some("video/mp4"))
                .max_by_key(|v| v.bit_rate.unwrap_or(0))
                .and_then(|v| v.url.clone())
        });

    MediaAttachment {
        media_key: m.media_key.clone(),
        kind,
        url: m.url.clone().or(best_variant_url),
        preview_image_url: m.preview_image_url.clone(),
        alt_text: m.alt_text.clone(),
        width: m.width,
        height: m.height,
        duration_ms: m.duration_ms,
    }
}

#[derive(Debug, Deserialize)]
struct TimelineResponse {
    data: Option<Vec<ApiTweet>>,
    includes: Option<ApiIncludes>,
    meta: Option<ApiMeta>,
}

#[derive(Debug, Deserialize)]
struct ApiIncludes {
    users: Option<Vec<ApiUser>>,
    media: Option<Vec<ApiMedia>>,
}

#[derive(Debug, Clone, Deserialize)]
struct ApiUser {
    id: String,
    name: String,
    username: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ApiMedia {
    media_key: String,
    #[serde(rename = "type")]
    media_type: Option<String>,
    url: Option<String>,
    preview_image_url: Option<String>,
    alt_text: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    duration_ms: Option<u64>,
    variants: Option<Vec<ApiMediaVariant>>,
}

#[derive(Debug, Clone, Deserialize)]
struct ApiMediaVariant {
    bit_rate: Option<u64>,
    content_type: Option<String>,
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiTweet {
    id: String,
    text: String,
    author_id: Option<String>,
    created_at: Option<String>,
    public_metrics: Option<ApiPublicMetrics>,
    attachments: Option<ApiAttachments>,
}

#[derive(Debug, Deserialize)]
struct ApiAttachments {
    media_keys: Option<Vec<String>>,
}

#[derive(Debug, Default, Deserialize)]
struct ApiPublicMetrics {
    #[serde(default)]
    like_count: u64,
    #[serde(default)]
    retweet_count: u64,
    #[serde(default)]
    reply_count: u64,
}

#[derive(Debug, Deserialize)]
struct ApiMeta {
    next_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CreateTweetResponse {
    data: CreatedTweetData,
}

#[derive(Debug, Deserialize)]
struct CreatedTweetData {
    id: String,
    text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_highest_bitrate_mp4_variant_for_video() {
        let raw = ApiMedia {
            media_key: "7_999".to_string(),
            media_type: Some("video".to_string()),
            url: None,
            preview_image_url: Some("https://pbs.twimg.com/thumb.jpg".to_string()),
            alt_text: Some("Demo clip".to_string()),
            width: Some(1920),
            height: Some(1080),
            duration_ms: Some(12_500),
            variants: Some(vec![
                ApiMediaVariant {
                    bit_rate: None,
                    content_type: Some("application/x-mpegURL".to_string()),
                    url: Some("https://video.twimg.com/stream.m3u8".to_string()),
                },
                ApiMediaVariant {
                    bit_rate: Some(256_000),
                    content_type: Some("video/mp4".to_string()),
                    url: Some("https://video.twimg.com/low.mp4".to_string()),
                },
                ApiMediaVariant {
                    bit_rate: Some(2_176_000),
                    content_type: Some("video/mp4".to_string()),
                    url: Some("https://video.twimg.com/hd.mp4".to_string()),
                },
            ]),
        };

        let media = api_media_to_domain(&raw);
        assert_eq!(media.kind, MediaKind::Video);
        assert_eq!(media.url.as_deref(), Some("https://video.twimg.com/hd.mp4"));
        assert_eq!(media.duration_ms, Some(12_500));
    }
}
