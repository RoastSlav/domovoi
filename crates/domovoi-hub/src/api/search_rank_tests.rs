//! Ranking cases written as searches a homelab owner makes, against a small mixed corpus.

use super::*;

fn now() -> Timestamp {
    "2026-12-03T12:00:00Z".parse().unwrap()
}

fn days_ago(days: i64) -> Option<Timestamp> {
    Some(now() - jiff::SignedDuration::from_hours(24 * days))
}

fn doc(title: &str) -> Doc {
    Doc {
        title: title.to_owned(),
        ..Doc::default()
    }
}

fn host(name: &str) -> Doc {
    Doc {
        kind: "host",
        context: "host server machine".to_owned(),
        prior: 0.3,
        ..doc(name)
    }
}

fn incident(title: &str, on: &str, age: i64, open: bool) -> Doc {
    Doc {
        kind: "incident",
        context: format!(
            "{on} incident alert problem {}",
            if open { "open" } else { "resolved" }
        ),
        at: days_ago(age),
        half_life_days: Some(3.0),
        prior: if open { 0.8 } else { 0.0 },
        ..doc(title)
    }
}

fn note(title: &str, on: &str, body: &str) -> Doc {
    Doc {
        kind: "note",
        context: format!("{on} note notes runbook"),
        body: body.to_owned(),
        at: days_ago(20),
        half_life_days: Some(90.0),
        prior: 0.2,
        ..doc(title)
    }
}

/// A corpus where the same words show up across kinds, as on a real hub.
fn corpus() -> Vec<Doc> {
    vec![
        host("nas"),
        host("nas-backup"),
        host("pihole"),
        incident("Disk almost full on /srv", "nas", 1, true),
        incident("Disk almost full on /srv", "nas", 9, false),
        incident("Disk almost full on /srv", "nas", 16, false),
        incident("Backup job failed", "nas-backup", 2, true),
        incident("nginx not responding", "pihole", 30, false),
        note(
            "Restoring backups",
            "nas",
            "Mount the snapshot, then run restic restore on the nas.",
        ),
        note(
            "Router notes",
            "",
            "The DHCP range on the router excludes the nas address.",
        ),
        Doc {
            kind: "package",
            keys: "nginx 1.27.0".to_owned(),
            context: "package".to_owned(),
            ..doc("nginx")
        },
    ]
}

/// The titles in ranked order (ties broken by position), and their scores.
fn search(text: &str, docs: &[Doc]) -> Vec<(String, f64)> {
    let ranked = rank(&Query::parse(text), docs, now());
    let mut out: Vec<(usize, String, f64)> = ranked
        .into_iter()
        .enumerate()
        .filter_map(|(i, r)| r.map(|r| (i, docs[i].title.clone(), r.score)))
        .collect();
    out.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
    out.into_iter().map(|(_, t, s)| (t, s)).collect()
}

fn titles(text: &str) -> Vec<String> {
    search(text, &corpus())
        .into_iter()
        .map(|(t, _)| t)
        .collect()
}

#[test]
fn a_host_name_finds_the_host_first_then_what_happened_on_it() {
    let found = titles("nas");
    assert_eq!(found[0], "nas");
    assert_eq!(found[1], "nas-backup");
    assert!(found.contains(&"Disk almost full on /srv".to_owned()));
}

#[test]
fn a_host_name_plus_a_word_finds_things_on_that_host_by_context() {
    let found = titles("nas disk");
    assert_eq!(found[0], "Disk almost full on /srv");
    assert!(!found.contains(&"pihole".to_owned()));
}

#[test]
fn the_open_and_recent_copy_of_a_repeating_incident_comes_first() {
    let docs = corpus();
    let ranked = rank(&Query::parse("disk full"), &docs, now());
    let fresh = ranked[3].as_ref().unwrap().score;
    let older = ranked[4].as_ref().unwrap().score;
    let oldest = ranked[5].as_ref().unwrap().score;
    assert!(fresh > older && older > oldest);
}

#[test]
fn half_typed_words_find_things_as_you_type() {
    assert_eq!(titles("pih")[0], "pihole");
    assert_eq!(titles("resto")[0], "Restoring backups");
    assert_eq!(titles("backup j")[0], "Backup job failed");
}

#[test]
fn a_typo_still_finds_the_word_but_below_the_right_spelling() {
    let found = search("ngnix", &corpus());
    assert_eq!(found[0].0, "nginx");
    let right = search("nginx", &corpus())[0].1;
    assert!(found[0].1 < right);
}

#[test]
fn plurals_and_tenses_meet() {
    assert!(titles("backup restore").contains(&"Restoring backups".to_owned()));
    assert!(titles("fail").contains(&"Backup job failed".to_owned()));
}

#[test]
fn a_kind_word_narrows_to_that_kind() {
    let found = titles("nas notes");
    assert_eq!(found[0], "Restoring backups");
    assert!(!found.contains(&"nas".to_owned()));
}

#[test]
fn a_kind_word_that_is_part_of_a_name_still_finds_that_name() {
    let docs = vec![
        Doc {
            kind: "rule",
            ..doc("Changing packages")
        },
        Doc {
            kind: "package",
            ..doc("nginx-tools")
        },
        Doc {
            kind: "rule",
            ..doc("Starting and stopping services")
        },
    ];
    for text in [
        "changing packages",
        "changing packages ",
        "chaning packages",
    ] {
        let found = search(text, &docs);
        assert_eq!(
            found.first().map(|f| f.0.as_str()),
            Some("Changing packages"),
            "{text}"
        );
    }
}

#[test]
fn a_state_word_finds_things_in_that_state() {
    let found = titles("open disk");
    assert_eq!(found, ["Disk almost full on /srv"]);
}

#[test]
fn a_match_in_the_title_beats_the_same_word_in_a_body() {
    let found = titles("router");
    assert_eq!(found[0], "Router notes");
    let found = titles("restic");
    assert_eq!(found, ["Restoring backups"]);
}

#[test]
fn rare_words_weigh_more_than_common_ones() {
    // "nas" is everywhere and "dhcp" is in one body: that body wins over nas things whose
    // titles hold only the common word.
    assert_eq!(titles("nas dhcp")[0], "Router notes");
}

#[test]
fn every_word_of_a_short_query_must_match() {
    assert!(titles("nginx docker").is_empty());
}

#[test]
fn a_long_query_may_drop_a_light_word() {
    assert_eq!(titles("how to restore nas backups")[0], "Restoring backups");
}

#[test]
fn initials_find_a_title() {
    assert_eq!(titles("bjf"), ["Backup job failed"]);
}

#[test]
fn freshness_and_need_never_lift_a_weak_match_over_a_strong_one() {
    let docs = vec![
        Doc {
            prior: 1.0,
            at: Some(now()),
            half_life_days: Some(1.0),
            body: "the backup".to_owned(),
            ..doc("Something waiting")
        },
        doc("Backup"),
    ];
    assert_eq!(search("backup", &docs)[0].0, "Backup");
}

#[test]
fn the_store_finding_a_record_keeps_it_with_a_floor() {
    let docs = vec![Doc {
        store_hit: true,
        ..doc("Unrelated title")
    }];
    let found = search("hidden words", &docs);
    assert_eq!(found.len(), 1);
    assert!(found[0].1 < 40.0);
}

#[test]
fn title_marks_cover_the_typed_start_of_a_word_in_browser_units() {
    let docs = vec![doc("Café backup")];
    let ranked = rank(&Query::parse("cafe bac"), &docs, now());
    assert_eq!(ranked[0].as_ref().unwrap().title_marks, [(0, 4), (5, 8)]);
}

#[test]
fn a_snippet_shows_the_body_match_on_one_line_with_marks() {
    let body = "First line.\nThen we mount the snapshot and run restic restore here, and more words \
                follow until the end of this long note body text.";
    let docs = vec![note("Restoring", "nas", body)];
    let ranked = rank(&Query::parse("restic"), &docs, now());
    let snippet = ranked[0].as_ref().unwrap().snippet.clone().unwrap();
    assert!(!snippet.text.contains('\n'));
    let (a, b) = snippet.marks[0];
    let marked: String = snippet
        .text
        .encode_utf16()
        .skip(a as usize)
        .take((b - a) as usize)
        .map(|u| char::from_u32(u32::from(u)).unwrap())
        .collect();
    assert_eq!(marked, "restic");
    assert!(snippet.text.starts_with('…') && snippet.text.ends_with('…'));
}

#[test]
fn no_snippet_when_the_title_already_shows_the_match() {
    let docs = vec![note("restic restore", "nas", "restic restore steps")];
    let ranked = rank(&Query::parse("restic"), &docs, now());
    assert!(ranked[0].as_ref().unwrap().snippet.is_none());
}

#[test]
fn an_empty_query_matches_nothing() {
    assert!(
        rank(&Query::parse(" - "), &corpus(), now())
            .iter()
            .all(Option::is_none)
    );
}

#[test]
fn a_finished_word_is_not_treated_as_half_typed() {
    let typing = Query::parse("bac");
    let done = Query::parse("bac ");
    assert!(typing.typing && !done.typing);
}

#[test]
fn a_title_that_is_the_whole_phrase_wins_even_with_filler_words() {
    let mut docs = corpus();
    docs.push(Doc {
        kind: "chat",
        ..doc("How is the backup?")
    });
    assert_eq!(
        titles_in("how is the backup", &docs)[0],
        "How is the backup?"
    );
}

fn titles_in(text: &str, docs: &[Doc]) -> Vec<String> {
    search(text, docs).into_iter().map(|(t, _)| t).collect()
}

#[test]
#[ignore = "prints rankings for a person to read"]
fn print_rankings() {
    for q in [
        "nas",
        "nas disk",
        "disk full",
        "backup",
        "backup j",
        "nas notes",
        "ngnix",
        "srv",
        "fail",
        "bjf",
        "how to restore nas backups",
        "router nas",
    ] {
        eprintln!("== {q}");
        for (t, s) in search(q, &corpus()) {
            eprintln!("  {s:6.1}  {t}");
        }
    }
}
