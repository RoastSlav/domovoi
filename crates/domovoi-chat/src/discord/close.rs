//! What a Discord gateway close code means, in a sentence a person can act on.
//!
//! The shard hands the close frame to the caller; without the code the log can only say
//! that the gateway closed, not whether the token, an intent or the library was at fault.

/// The close code and reason the gateway sent when it closed the connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Close {
    /// The WebSocket close code (4000 and up are Discord's own).
    pub(crate) code: u16,
    /// The reason text the gateway sent, possibly empty.
    pub(crate) reason: String,
}

impl Close {
    /// Whether Discord will refuse the same connection again, so the shard stops for good:
    /// the token is refused, or the shard or intents are not allowed.
    pub(crate) fn is_fatal(&self) -> bool {
        matches!(self.code, 4004 | 4010..=4014)
    }

    /// What this close means and what to do about it.
    pub(crate) fn meaning(&self) -> &'static str {
        match self.code {
            4004 => "the bot token was refused (authentication failed): paste a valid bot token",
            4010 | 4011 => {
                "the shard setting was refused: this bot needs sharding set up in the Discord developer portal"
            }
            4012 => "the gateway version this build uses is no longer accepted: update Domovoi",
            4013 => "the bot asked for an intent Discord does not know: update Domovoi",
            4014 => {
                "the bot asked for an intent that is not enabled: turn on the Message Content intent for the bot in the Discord developer portal"
            }
            4000 => "Discord had an unknown error; it reconnects by itself",
            4001 | 4002 => "Discord did not understand what the bot sent; it reconnects by itself",
            4003 | 4005 => {
                "the bot sent something before it signed in, or signed in twice; it reconnects by itself"
            }
            4007 | 4009 => "the session was out of date or timed out; it reconnects by itself",
            4008 => "the bot sent too fast and was cut off; it reconnects by itself",
            1000 | 1001 => "Discord ended the connection normally; it reconnects by itself",
            1006 => {
                "the connection dropped without a close frame (network trouble); it reconnects by itself"
            }
            _ => "the gateway closed the connection with a code this build has no name for",
        }
    }

    /// `code=4014 reason="..." meaning`, for a log line.
    pub(crate) fn text(&self) -> String {
        if self.reason.is_empty() {
            format!("close code {}: {}", self.code, self.meaning())
        } else {
            format!(
                "close code {} (\"{}\"): {}",
                self.code,
                self.reason,
                self.meaning()
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Close;

    fn close(code: u16) -> Close {
        Close {
            code,
            reason: String::new(),
        }
    }

    #[test]
    fn the_fatal_codes_say_what_to_fix() {
        assert!(close(4004).is_fatal());
        assert!(close(4014).is_fatal());
        assert!(!close(4000).is_fatal());
        assert!(!close(1000).is_fatal());
        assert!(close(4014).text().contains("Message Content intent"));
        assert!(close(4004).text().contains("bot token was refused"));
        assert!(close(4004).text().starts_with("close code 4004:"));
    }

    #[test]
    fn a_reason_from_the_gateway_is_quoted() {
        let c = Close {
            code: 4014,
            reason: "Disallowed intent(s).".to_owned(),
        };
        assert!(
            c.text().contains("\"Disallowed intent(s).\""),
            "{}",
            c.text()
        );
    }
}
