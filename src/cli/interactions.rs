use crate::provider::XProvider;
use anyhow::{anyhow, Result};

fn require_non_empty<'a>(value: &'a str, label: &str) -> Result<&'a str> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("{label} cannot be empty."));
    }
    Ok(trimmed)
}

pub async fn handle_reply(provider: &dyn XProvider, post_id: &str, text: &str) -> Result<()> {
    let id = require_non_empty(post_id, "Post ID")?;
    let body = require_non_empty(text, "Reply text")?;
    let created = provider.reply_to_post(id, body).await?;
    println!("Replied to {id} (new id: {}): {}", created.id, created.text);
    Ok(())
}

pub async fn handle_like(provider: &dyn XProvider, post_id: &str) -> Result<()> {
    let id = require_non_empty(post_id, "Post ID")?;
    provider.like_post(id).await?;
    println!("Liked post {id}.");
    Ok(())
}

pub async fn handle_repost(provider: &dyn XProvider, post_id: &str) -> Result<()> {
    let id = require_non_empty(post_id, "Post ID")?;
    provider.repost(id).await?;
    println!("Reposted post {id}.");
    Ok(())
}

pub async fn handle_quote(provider: &dyn XProvider, post_id: &str, text: &str) -> Result<()> {
    let id = require_non_empty(post_id, "Post ID")?;
    let body = require_non_empty(text, "Quote text")?;
    let created = provider.quote_post(id, body).await?;
    println!("Quoted {id} (new id: {}): {}", created.id, created.text);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::mock::MockXProvider;

    #[tokio::test]
    async fn interactions_dispatch_to_mock_provider() {
        let mock = MockXProvider::with_sample_feed();
        handle_reply(&mock, "1001", "Great thread!")
            .await
            .expect("reply");
        handle_like(&mock, "1001").await.expect("like");
        handle_repost(&mock, "1002").await.expect("repost");
        handle_quote(&mock, "1002", "Agreed!")
            .await
            .expect("quote");

        let state = mock.state.lock().unwrap();
        assert_eq!(
            state.replies,
            vec![("1001".to_string(), "Great thread!".to_string())]
        );
        assert_eq!(state.liked_ids, vec!["1001".to_string()]);
        assert_eq!(state.reposted_ids, vec!["1002".to_string()]);
        assert_eq!(
            state.quotes,
            vec![("1002".to_string(), "Agreed!".to_string())]
        );
    }
}
