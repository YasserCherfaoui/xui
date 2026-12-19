use crate::provider::{FeedPage, XProvider};
use anyhow::{Context, Result};

pub fn format_feed_json(page: &FeedPage) -> Result<String> {
    serde_json::to_string_pretty(page).context("Failed to serialize feed to JSON")
}

pub fn format_feed_text(page: &FeedPage) -> String {
    if page.posts.is_empty() {
        return "No posts in feed.".to_string();
    }

    let mut out = String::new();
    for (idx, post) in page.posts.iter().enumerate() {
        if idx > 0 {
            out.push_str("\n---\n");
        }
        let timestamp = post.created_at.as_deref().unwrap_or("unknown time");
        out.push_str(&format!(
            "@{} ({}) • {} • id:{}\n{}\n♥ {}  ↻ {}  ↩ {}",
            post.author.username,
            post.author.name,
            timestamp,
            post.id,
            post.text,
            post.like_count,
            post.repost_count,
            post.reply_count,
        ));
    }
    out
}

pub async fn handle_feed(provider: &dyn XProvider, limit: usize, json: bool) -> Result<()> {
    let page = provider.get_home_feed(limit, None).await?;
    if json {
        println!("{}", format_feed_json(&page)?);
    } else {
        println!("{}", format_feed_text(&page));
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
    }

    #[tokio::test]
    async fn feed_text_output_contains_author_and_body() {
        let mock = MockXProvider::with_sample_feed();
        let page = mock.get_home_feed(2, None).await.expect("get feed");
        let text = format_feed_text(&page);
        assert!(text.contains("@ada"));
        assert!(text.contains("Hello from xui mock feed!"));
        assert!(text.contains("@rustlang"));
    }
}
