//! A settings change whose chat gateway cannot log in is not kept.

use std::sync::Arc;

use async_trait::async_trait;
use domovoi_core::Card;
use domovoi_core::ports::{ChatError, ChatGateway, InteractionSink, MessageRef, ThreadRef};

use super::at;
use super::harness::Harness;

/// A fake Discord whose login check answers with a fixed result.
struct FakeDiscord {
    login: Result<(), ChatError>,
}

#[async_trait]
impl ChatGateway for FakeDiscord {
    fn platform(&self) -> &str {
        "discord"
    }

    async fn post_card(&self, _card: &Card) -> Result<MessageRef, ChatError> {
        Err(ChatError::NotFound)
    }

    async fn update_card(&self, _msg: &MessageRef, _card: &Card) -> Result<(), ChatError> {
        Ok(())
    }

    async fn open_thread(&self, _msg: &MessageRef, _title: &str) -> Result<ThreadRef, ChatError> {
        Err(ChatError::NotFound)
    }

    async fn reply(&self, _thread: &ThreadRef, _text: &str) -> Result<(), ChatError> {
        Ok(())
    }

    async fn run(&self, _sink: Arc<dyn InteractionSink>) -> Result<(), ChatError> {
        Ok(())
    }

    async fn verify_login(&self) -> Result<(), ChatError> {
        self.login.clone()
    }
}

async fn verdict(login: Result<(), ChatError>) -> Result<(), String> {
    let gateway: Arc<dyn ChatGateway> = Arc::new(FakeDiscord { login });
    let harness = Harness::with_gateways("", at("2026-11-29T10:00:00Z"), vec![gateway]).await;
    let runtime = harness.runtime.as_ref().unwrap();
    runtime
        .verify_gateways()
        .await
        .map_err(|err| err.to_string())
}

#[tokio::test]
async fn a_refused_bot_token_fails_the_settings_check_with_the_reason() {
    let err = verdict(Err(ChatError::Rejected(
        "discord rejected the bot token".to_owned(),
    )))
    .await
    .unwrap_err();
    assert!(err.contains("discord refused the login"), "{err}");
    assert!(err.contains("rejected the bot token"), "{err}");
}

#[tokio::test]
async fn a_good_token_passes_the_settings_check() {
    verdict(Ok(())).await.unwrap();
}

#[tokio::test]
async fn an_unreachable_platform_does_not_fail_the_settings_check() {
    verdict(Err(ChatError::Transport("no route".to_owned())))
        .await
        .unwrap();
}
