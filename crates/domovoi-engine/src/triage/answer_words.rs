//! Checks and fallbacks for the words of a chat answer.

/// Whether `answer` offers a read tool ("I could use `request_evidence`") that it did not call.
pub(super) fn offers_instead_of_running(answer: &str) -> bool {
    let lower = answer.to_lowercase();
    [
        "i could use",
        "i can use",
        "i could run",
        "i would use",
        "could use `",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase))
        || lower.contains("request_evidence")
}

/// What an answer says when the model wrote nothing: in an all-hosts chat it most often wanted
/// a read it does not have there.
pub(super) fn empty_answer(about_a_host: bool) -> &'static str {
    if about_a_host {
        "I could not put an answer together for that. Try asking it another way."
    } else {
        "I could not answer that from what Domovoi already has: it likely needs a read of a \
host, which an all-hosts chat cannot do. Move this chat to a host and ask again."
    }
}

#[cfg(test)]
mod tests {
    use super::{empty_answer, offers_instead_of_running};

    #[test]
    fn an_offer_to_use_a_tool_is_caught_and_a_plain_answer_is_not() {
        assert!(offers_instead_of_running(
            "I did not check. I could use `request_evidence` with `docker_ps`."
        ));
        assert!(!offers_instead_of_running("Five containers are running."));
    }

    #[test]
    fn an_empty_all_hosts_answer_points_at_moving_the_chat() {
        assert!(empty_answer(false).contains("Move this chat to a host"));
        assert!(!empty_answer(true).contains("Move this chat"));
    }
}
