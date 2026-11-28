//! Which commit a build reports. Shared by `build.rs` and its test (`tests/build_commit.rs`),
//! so the rule is tested without running a build.

/// How many characters of the commit id a build reports.
const SHORT_LEN: usize = 12;

/// The commit in the `COMMIT` file that `git archive` fills in (the file holds
/// `$Format:%H$`, which the `export-subst` attribute expands in an archive only). `None` for
/// a checkout, where the text is still the placeholder, and for anything that is not a
/// commit id, so a damaged file reads as unknown instead of printing garbage.
pub fn from_archive_file(text: &str) -> Option<String> {
    let id = text.trim();
    let is_id = id.len() >= 7 && id.chars().all(|c| c.is_ascii_hexdigit());
    is_id.then(|| id.chars().take(SHORT_LEN).collect())
}

/// The commit a build reports: the one named by the build environment (an empty value or the
/// `unknown` a Docker build argument defaults to counts as not named), else the one in the
/// git directory, else the one in an archive's `COMMIT` file, else `unknown`.
pub fn choose(
    from_env: Option<String>,
    from_git: Option<String>,
    from_archive: Option<String>,
) -> String {
    from_env
        .filter(|commit| !commit.is_empty() && commit != "unknown")
        .or(from_git)
        .or(from_archive)
        .unwrap_or_else(|| "unknown".to_owned())
}
