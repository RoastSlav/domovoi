//! The commit a build reports, including a build from `git archive` (no `.git` directory).

#[path = "../build_commit.rs"]
mod build_commit;

use build_commit::{choose, from_archive_file};

#[test]
fn an_archive_without_a_git_directory_reports_the_commit_git_archive_wrote() {
    let expanded = "9b19fbc4e0a1c7d2f3b4a5968778695a4b3c2d1e\n";
    let from_file = from_archive_file(expanded);
    assert_eq!(from_file.as_deref(), Some("9b19fbc4e0a1"));
    assert_eq!(choose(None, None, from_file), "9b19fbc4e0a1");
}

#[test]
fn a_checkout_where_the_placeholder_was_never_expanded_is_unknown_not_the_placeholder() {
    assert_eq!(from_archive_file("$Format:%H$\n"), None);
    assert_eq!(from_archive_file(""), None);
    assert_eq!(from_archive_file("not a commit"), None);
    assert_eq!(
        choose(None, None, from_archive_file("$Format:%H$")),
        "unknown"
    );
}

#[test]
fn the_build_environment_wins_over_git_and_the_archive_file() {
    assert_eq!(
        choose(
            Some("abc1234".to_owned()),
            Some("def5678".to_owned()),
            Some("0123456".to_owned())
        ),
        "abc1234"
    );
    assert_eq!(
        choose(
            Some(String::new()),
            Some("def5678".to_owned()),
            Some("0123456".to_owned())
        ),
        "def5678"
    );
}

#[test]
fn a_build_argument_left_at_unknown_does_not_hide_the_archive_commit() {
    assert_eq!(
        choose(Some("unknown".to_owned()), None, Some("0123456".to_owned())),
        "0123456"
    );
}
