use crate::provider::{FeedPage, XProvider};
use crate::text::{format_display_text, media_item_label};
use anyhow::{Context, Result};

pub fn format_feed_json(page: &FeedPage) -> Result<String> {
    serde_json::to_string_pretty(page).context("Failed to serialize feed to JSON")
}

pub fn format_feed_text(page: &FeedPage, enable_bidi: bool) -> String {
    if page.posts.is_empty() {
        return "No posts in feed.".to_string();
    }

    let mut out = String::new();
    for (idx, post) in page.posts.iter().enumerate() {
        if idx > 0 {
            out.push_str("\n---\n");
        }
        let timestamp = post.created_at.as_deref().unwrap_or("unknown time");
        let name = format_display_text(&post.author.name, enable_bidi);
        let body = format_display_text(&post.text, enable_bidi);
        out.push_str(&format!(
            "@{} ({}) • {} • id:{}\n{}",
            post.author.username, name, timestamp, post.id, body,
        ));
        for media in &post.media {
            out.push_str(&format!("\n  {}", media_item_label(media)));
            if let Some(alt) = &media.alt_text {
                if !alt.trim().is_empty() {
                    out.push_str(&format!(
                        " — {}",
                        format_display_text(alt, enable_bidi)
                    ));
                }
            }
            if let Some(url) = media.best_url() {
                out.push_str(&format!("\n    {url}"));
            }
        }
        out.push_str(&format!(
            "\n♥ {}  ↻ {}  ↩ {}",
            post.like_count, post.repost_count, post.reply_count,
        ));
    }
    out
}

pub async fn handle_feed(
    provider: &dyn XProvider,
    limit: usize,
    json: bool,
    enable_bidi: bool,
) -> Result<()> {
    let page = provider.get_home_feed(limit, None).await?;
    if json {
        println!("{}", format_feed_json(&page)?);
    } else {
        println!("{}", format_feed_text(&page, enable_bidi));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::mock::MockXProvider;

    #[tokio::test]
    async fn feed_json_output_is_valid() {
        let mock = MockXProvider::with_sample_feed();
        let page = mock.get_home_feed(1, None).await.expect("get feed");
        let json = format_feed_json(&page).expect("format json");
        let value: serde_json::Value = serde_json::from_str(&json).expect("valid json");
        assert_eq!(value["posts"].as_array().unwrap().len(), 1);
        assert_eq!(value["posts"][0]["id"], "1001");
        assert_eq!(value["posts"][0]["media"][0]["kind"], "photo");
    }

    #[tokio::test]
    async fn feed_text_output_contains_author_body_and_media() {
        let mock = MockXProvider::with_sample_feed();
        let page = mock.get_home_feed(2, None).await.expect("get feed");
        let text = format_feed_text(&page, true);
        assert!(text.contains("@ada"));
        assert!(text.contains("Hello from xui mock feed!"));
        assert!(text.contains("📷 Photo 1280×720"));
        assert!(text.contains("https://pbs.twimg.com/media/example.jpg"));
        assert!(text.contains("@rustlang"));
    }
}
