//! Telegram: incident cards as messages with inline buttons, a topic or reply thread per
//! incident, follow-up messages, bot commands, and one-way messages such as digests, through
//! the Bot API (ADR 0049).
//!
//! The gateway only translates. Every press, thread message and command goes to the
//! [`InteractionSink`](domovoi_core::ports::InteractionSink), which decides whether the
//! Telegram user may do anything. Updates arrive by long polling, so the hub opens no
//! inbound port for Telegram.
//!
//! The bot token is part of every request URL. It is held in a `SecretString`, built into a
//! URL only inside [`api`], and scrubbed from every error text that leaves this module.

pub mod api;
pub mod callbacks;
pub mod commands;
pub mod gateway;
pub mod html;
pub mod render;
pub mod settings;
pub(crate) mod shared;
pub(crate) mod threads;
pub(crate) mod updates;

pub use gateway::{PLATFORM, TelegramGateway};
pub use settings::TelegramSettings;
