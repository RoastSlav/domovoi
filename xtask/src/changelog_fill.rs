//! `cargo xtask changelog-fill`: lists every pull request merged since the last release in the
//! newest section of `CHANGELOG.md`.
//!
//! release-plz writes a package's changelog from the commits that change files inside the
//! listed crates, so a change made only under `web/`, `deploy/` or the repository's own files
//! (such as the release configuration) never reaches it. The release workflow runs this on the
//! release pull request's branch after release-plz has written its section: each merged pull
//! request the section does not name yet is added under the heading its Conventional Commit type
//! gives it, in release-plz's own line format. Entries release-plz wrote are left as they are.

use std::path::Path;
use std::process::Command;

/// Where a pull request number links to.
const PULL_URL: &str = "https://github.com/RoastSlav/domovoi/pull/";

/// The headings of a section, in the order release-plz writes them.
const HEADINGS: [&str; 7] = [
    "Added",
    "Changed",
    "Deprecated",
    "Removed",
    "Fixed",
    "Security",
    "Other",
];

/// Adds the missing pull requests to the newest section of `CHANGELOG.md` under `root`.
pub fn run(root: &Path) -> anyhow::Result<()> {
    let tag = git(
        root,
        &["describe", "--tags", "--abbrev=0", "--match", "v*", "HEAD"],
    )?;
    let range = format!("{}..HEAD", tag.trim());
    let subjects = git(root, &["log", "--first-parent", "--format=%s", &range])?;
    let path = root.join("CHANGELOG.md");
    let text = std::fs::read_to_string(&path)?;
    let commits: Vec<&str> = subjects.lines().collect();
    let released = tag.trim().trim_start_matches('v');
    let (filled, added) = fill(&text, &commits, released);
    if added.is_empty() {
        println!(
            "changelog-fill: every change since {} is listed",
            tag.trim()
        );
        return Ok(());
    }
    std::fs::write(&path, filled)?;
    for line in &added {
        println!("changelog-fill: added {line}");
    }
    Ok(())
}

/// Prints the newest released section of `CHANGELOG.md` under `root` without its title, as
/// the notes of the GitHub release. release-plz writes the notes from the commits it saw, so
/// the pull requests this command added would be missing from them.
pub fn print_section(root: &Path) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(root.join("CHANGELOG.md"))?;
    let (_, body) = newest_section(&text)
        .ok_or_else(|| anyhow::anyhow!("CHANGELOG.md has no released section"))?;
    println!("{}", body.trim());
    Ok(())
}

/// Rewrites the release pull request's description in `file`: the section release-plz put
/// there is replaced with the newest section of `CHANGELOG.md` under `root`.
pub fn pr_body(root: &Path, file: &Path) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(root.join("CHANGELOG.md"))?;
    let (title, body) = newest_section(&text)
        .ok_or_else(|| anyhow::anyhow!("CHANGELOG.md has no released section"))?;
    let section = format!("{title}\n\n{}", body.trim());
    let old = std::fs::read_to_string(file)?;
    let new = replace_pr_section(&old, &section)
        .ok_or_else(|| anyhow::anyhow!("the description has no changelog section to replace"))?;
    std::fs::write(file, new)?;
    Ok(())
}

/// The title line and the body of the newest section that is not `Unreleased`.
fn newest_section(text: &str) -> Option<(&str, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.starts_with("## [") && !l.starts_with("## [Unreleased]"))?;
    let body = lines[start + 1..]
        .iter()
        .take_while(|l| !l.starts_with("## ["))
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    Some((lines[start], body))
}

/// `description` with its section (from the line starting `## [` to the `</blockquote>` that
/// closes it) replaced by `section`; `None` when there is no such section.
fn replace_pr_section(description: &str, section: &str) -> Option<String> {
    let start = description.find("\n## [")? + 1;
    let end = start + description[start..].find("</blockquote>")?;
    Some(format!(
        "{}{section}\n{}",
        &description[..start],
        &description[end..]
    ))
}

/// Runs git in `root` and returns what it printed.
fn git(root: &Path, args: &[&str]) -> anyhow::Result<String> {
    let output = Command::new("git").current_dir(root).args(args).output()?;
    if !output.status.success() {
        anyhow::bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// One merged pull request, read from its squash commit's subject.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Merged {
    heading: &'static str,
    number: u32,
    line: String,
}

/// Reads `type(scope)!: description (#N)`. A subject without a pull request number, or a
/// release commit, is not a change to list.
fn parse(subject: &str) -> Option<Merged> {
    let subject = subject.trim();
    let open = subject.rfind(" (#")?;
    let number: u32 = subject[open + 3..].strip_suffix(')')?.parse().ok()?;
    let head = &subject[..open];
    let (prefix, description) = head.split_once(": ")?;
    let prefix = prefix.trim_end_matches('!');
    let (kind, scope) = match prefix.split_once('(') {
        Some((kind, rest)) => (kind, rest.strip_suffix(')')),
        None => (prefix, None),
    };
    if kind == "chore" && description.starts_with("release") {
        return None;
    }
    let heading = match kind {
        "feat" => "Added",
        "fix" => "Fixed",
        _ => "Other",
    };
    let scope = scope.map(|s| format!("*({s})* ")).unwrap_or_default();
    let line = format!("- {scope}{description} ([#{number}]({PULL_URL}{number}))");
    Some(Merged {
        heading,
        number,
        line,
    })
}

/// The changelog with every pull request of `subjects` the newest section lacks, and the lines
/// added. Only a section for a version newer than `released` (the last tag's version) is
/// filled: when the newest section is the released one, there is no release in the making and
/// the changelog is returned unchanged.
fn fill(text: &str, subjects: &[&str], released: &str) -> (String, Vec<String>) {
    let lines: Vec<&str> = text.lines().collect();
    let Some(start) = lines
        .iter()
        .position(|l| l.starts_with("## [") && !l.starts_with("## [Unreleased]"))
    else {
        return (text.to_owned(), Vec::new());
    };
    if lines[start].starts_with(&format!("## [{released}]")) {
        return (text.to_owned(), Vec::new());
    }
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.starts_with("## ["))
        .map_or(lines.len(), |i| start + 1 + i);
    let section = lines[start..end].join("\n");
    let mut seen = std::collections::BTreeSet::new();
    let missing: Vec<Merged> = subjects
        .iter()
        .filter_map(|s| parse(s))
        .filter(|m| !section.contains(&format!("({PULL_URL}{})", m.number)))
        .filter(|m| seen.insert(m.number))
        .collect();
    if missing.is_empty() {
        return (text.to_owned(), Vec::new());
    }

    let mut body: Vec<String> = lines[start + 1..end]
        .iter()
        .map(|l| (*l).to_owned())
        .collect();
    let mut added = Vec::new();
    for merged in missing {
        insert(&mut body, &merged);
        added.push(merged.line);
    }
    let mut out: Vec<String> = lines[..=start].iter().map(|l| (*l).to_owned()).collect();
    out.extend(body);
    out.extend(lines[end..].iter().map(|l| (*l).to_owned()));
    let mut joined = out.join("\n");
    if text.ends_with('\n') {
        joined.push('\n');
    }
    (joined, added)
}

/// Puts `merged` at the end of its heading's list in `body` (a section without its title
/// line), creating the heading in release-plz's order when the section has none.
fn insert(body: &mut Vec<String>, merged: &Merged) {
    let title = format!("### {}", merged.heading);
    if let Some(at) = body.iter().position(|l| *l == title) {
        let mut last = at;
        for (i, line) in body.iter().enumerate().skip(at + 1) {
            if line.starts_with("### ") {
                break;
            }
            if line.starts_with("- ") {
                last = i;
            }
        }
        let place = if last == at { at + 2 } else { last + 1 };
        let place = place.min(body.len());
        if last == at && body.get(at + 1).is_none_or(|l| !l.is_empty()) {
            body.insert(at + 1, String::new());
        }
        body.insert(place, merged.line.clone());
        return;
    }
    let rank = |h: &str| {
        HEADINGS
            .iter()
            .position(|x| *x == h)
            .unwrap_or(HEADINGS.len())
    };
    let mine = rank(merged.heading);
    // Before the first heading that comes later in the order, else after the section's text.
    let before = body.iter().position(|l| {
        l.strip_prefix("### ")
            .is_some_and(|h| rank(h.trim()) > mine)
    });
    let block = [title, String::new(), merged.line.clone(), String::new()];
    match before {
        Some(at) => {
            for (offset, line) in block.into_iter().enumerate() {
                body.insert(at + offset, line);
            }
        }
        None => {
            while body.last().is_some_and(String::is_empty) {
                body.pop();
            }
            body.push(String::new());
            body.extend(block);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{fill, newest_section, parse, replace_pr_section};

    const RELEASED: &str = "# Changelog\n\n## [Unreleased]\n\n\
## [0.1.2](https://example/compare) - 2026-12-04\n\n\
### Fixed\n\n\
- *(engine)* waiting investigations take model runs in order ([#216](https://github.com/RoastSlav/domovoi/pull/216))\n\n\
## [0.1.1](https://example/compare) - 2026-12-03\n\n\
### Other\n\n\
- *(deps)* bump bollard ([#208](https://github.com/RoastSlav/domovoi/pull/208))\n";

    #[test]
    fn reads_a_squash_subject_and_skips_release_commits() {
        let merged = parse("fix(web): offer only the kinds that wait (#218)").unwrap();
        assert_eq!(merged.heading, "Fixed");
        assert_eq!(
            merged.line,
            "- *(web)* offer only the kinds that wait ([#218](https://github.com/RoastSlav/domovoi/pull/218))"
        );
        assert_eq!(
            parse("feat!: a breaking thing (#3)").unwrap().heading,
            "Added"
        );
        assert_eq!(parse("ci: bump actions (#205)").unwrap().heading, "Other");
        assert!(parse("chore: release v0.1.1 (#213)").is_none());
        assert!(parse("fix: no number here").is_none());
    }

    #[test]
    fn adds_only_what_the_newest_section_lacks_under_its_heading() {
        let subjects = [
            "fix(release): put the helper crate back in the version group (#219)",
            "fix(web): offer only the kinds that wait (#218)",
            "fix(engine): waiting investigations take model runs in order (#216)",
        ];
        let (text, added) = fill(RELEASED, &subjects, "0.1.1");
        assert_eq!(added.len(), 2, "{added:?}");
        let fixed: Vec<&str> = text
            .lines()
            .skip_while(|l| *l != "### Fixed")
            .take_while(|l| !l.starts_with("## [0.1.1]"))
            .filter(|l| l.starts_with("- "))
            .collect();
        assert_eq!(fixed.len(), 3, "{text}");
        assert!(fixed[0].contains("#216"));
        assert!(text.contains("*(release)* put the helper crate back"));
        // An older section is never touched, even when it lacks a number.
        assert!(text.ends_with(
            "- *(deps)* bump bollard ([#208](https://github.com/RoastSlav/domovoi/pull/208))\n"
        ));
    }

    #[test]
    fn creates_a_missing_heading_in_release_plz_order() {
        let (text, added) = fill(
            RELEASED,
            &["feat(hub): a new page (#230)", "ci: tidy (#231)"],
            "0.1.1",
        );
        assert_eq!(added.len(), 2);
        let headings: Vec<&str> = text
            .lines()
            .take_while(|l| !l.starts_with("## [0.1.1]"))
            .filter(|l| l.starts_with("### "))
            .collect();
        assert_eq!(headings, ["### Added", "### Fixed", "### Other"], "{text}");
    }

    #[test]
    fn the_release_notes_are_the_newest_section_as_the_file_has_it() {
        let (title, body) = newest_section(RELEASED).unwrap();
        assert!(title.starts_with("## [0.1.2]"));
        assert!(body.trim().starts_with("### Fixed"));
        assert!(body.contains("#216") && !body.contains("#208"), "{body}");
    }

    #[test]
    fn the_pr_description_takes_the_section_and_keeps_the_rest() {
        let description =
            "## New release\n\n<blockquote>\n\n## [0.1.2](x) - d\n\n- old\n</blockquote>\n\nfooter";
        let new = replace_pr_section(description, "## [0.1.2](x) - d\n\n- one\n- two").unwrap();
        assert_eq!(
            new,
            "## New release\n\n<blockquote>\n\n## [0.1.2](x) - d\n\n- one\n- two\n</blockquote>\n\nfooter"
        );
        assert!(replace_pr_section("no section", "x").is_none());
    }

    #[test]
    fn a_released_section_is_never_filled() {
        let (text, added) = fill(RELEASED, &["fix(web): late (#240)"], "0.1.2");
        assert!(added.is_empty(), "0.1.2 is already tagged: {added:?}");
        assert_eq!(text, RELEASED);
    }

    #[test]
    fn a_complete_section_is_left_byte_for_byte() {
        let (text, added) = fill(
            RELEASED,
            &["fix(engine): waiting investigations take model runs in order (#216)"],
            "0.1.1",
        );
        assert!(added.is_empty());
        assert_eq!(text, RELEASED);
    }
}
