use crate::provider::XProvider;
use anyhow::{anyhow, Result};

pub async fn handle_post(provider: &dyn XProvider, text: &str) -> Result<()> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("Post text cannot be empty."));
    }
    let created = provider.create_post(trimmed).await?;
    println!("Posted (id: {}): {}", created.id, created.text);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::mock::MockXProvider;

    #[tokio::test]
    async fn post_dispatches_to_provider() {
        let mock = MockXProvider::default();
        handle_post(&mock, "Shipping xui v1.0.0")
            .await
            .expect("create post");
        let state = mock.state.lock().unwrap();
        assert_eq!(state.created_posts, vec!["Shipping xui v1.0.0"]);
    }

    #[tokio::test]
    async fn post_rejects_empty_text() {
        let mock = MockXProvider::default();
        assert!(handle_post(&mock, "   ").await.is_err());
    }
}
