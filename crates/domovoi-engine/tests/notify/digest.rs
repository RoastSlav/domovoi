//! The daily digest: quiet hosts collapse, changes show deltas, free space projects.

use domovoi_core::{
    Advisory, AdvisoryId, AdvisoryKind, DigestFact, FactValue, Host, HostId, HostKind, HostName,
    Severity, Verdict,
};
use domovoi_engine::digest::{DigestInputs, DigestService, build_digest, projection};
use domovoi_engine::render;
use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use uuid::Uuid;

use crate::harness::{open, sofia, ts};

fn host(name: &str, n: u128) -> Host {
    Host {
        id: HostId::from_uuid(Uuid::from_u128(
            0x0190_0000_0000_7000_8000_0000_0000_3000 + n,
        )),
        name: HostName::parse(name).unwrap(),
        kind: HostKind::Remote,
        labels: Default::default(),
        created_at: ts("2026-01-01T00:00:00Z"),
    }
}

fn fact(host: &Host, key: &str, label: &str, value: f64, unit: &str, at: Timestamp) -> DigestFact {
    DigestFact {
        host: host.id,
        key: key.to_owned(),
        label: label.to_owned(),
        value: FactValue::Number(value),
        unit: Some(unit.to_owned()),
        observed_at: at,
    }
}

const GB: f64 = 1e9;

/// Pool free space falling `per_day` GB a day for 14 days, ending at `free` GB today.
fn shrinking(
    host: &Host,
    free: f64,
    per_day: f64,
    today: Timestamp,
) -> (Vec<DigestFact>, Vec<DigestFact>) {
    let mut history = Vec::new();
    for day in (1..=14).rev() {
        let at = today - SignedDuration::from_hours(24 * day);
        let value = (free + per_day * day as f64) * GB;
        history.push(fact(
            host,
            "zfs.tank.free_bytes",
            "Pool free",
            value,
            "bytes",
            at,
        ));
    }
    let today = vec![fact(
        host,
        "zfs.tank.free_bytes",
        "Pool free",
        free * GB,
        "bytes",
        today,
    )];
    (today, history)
}

fn digest(
    hosts: &[Host],
    today: &[DigestFact],
    history: &[DigestFact],
    incidents: &[domovoi_core::Incident],
    advisories: &[Advisory],
    now: Timestamp,
) -> domovoi_core::Digest {
    let tz = TimeZone::UTC;
    build_digest(&DigestInputs {
        date: now.to_zoned_datetime(tz.clone()).date(),
        hosts,
        facts_today: today,
        facts_history: history,
        open_incidents: incidents,
        advisories,
        tz: &tz,
        now,
    })
}

#[test]
fn quiet_host_collapses_to_one_line() {
    let now = ts("2026-10-31T09:00:00Z");
    let pi = host("pi", 1);
    let today = vec![fact(&pi, "disk.root.used_pct", "Root used", 41.0, "%", now)];
    let history = vec![fact(
        &pi,
        "disk.root.used_pct",
        "Root used",
        41.2,
        "%",
        now - SignedDuration::from_hours(24),
    )];
    let digest = digest(&[pi], &today, &history, &[], &[], now);
    assert!(digest.hosts[0].quiet, "a 0.2-point wobble is not a change");
    let text = render::digest(&digest);
    let pi_lines: Vec<&str> = text.lines().filter(|l| l.contains("pi")).collect();
    assert_eq!(pi_lines, ["pi: healthy, nothing changed"]);
}

#[test]
fn changed_fact_shows_delta() {
    let now = ts("2026-10-31T09:00:00Z");
    let nas = host("nas", 2);
    let (today, history) = shrinking(&nas, 480.0, 41.0 / 7.0, now);
    let digest = digest(&[nas], &today, &history, &[], &[], now);
    let nas = &digest.hosts[0];
    assert!(!nas.quiet);
    assert!(
        nas.lines[0].starts_with("Pool free 480 GB, down 41 GB in 7d"),
        "{}",
        nas.lines[0]
    );
    assert!((nas.trends[0].delta + 41.0 * GB).abs() < 1e6);
}

#[test]
fn declining_free_space_projects_time_to_full() {
    let now = ts("2026-10-31T09:00:00Z");
    let nas = host("nas", 2);
    // 480 GB left, losing ~5.9 GB a day: about 82 days, ~12 weeks.
    let (today, history) = shrinking(&nas, 480.0, 41.0 / 7.0, now);
    let digest = digest(&[nas], &today, &history, &[], &[], now);
    let line = &digest.hosts[0].lines[0];
    assert!(line.ends_with("full in ~12 weeks at this rate"), "{line}");
    assert_eq!(
        digest.hosts[0].trends[0].projection.as_deref(),
        Some("full in ~12 weeks at this rate")
    );
}

#[test]
fn projection_hidden_beyond_180_days() {
    let now = ts("2026-10-31T09:00:00Z");
    let nas = host("nas", 2);
    // 2 TB left, losing 5 GB a day: 400 days.
    let (today, history) = shrinking(&nas, 2000.0, 5.0, now);
    let points: Vec<(Timestamp, f64)> = history
        .iter()
        .chain(&today)
        .map(|f| {
            (
                f.observed_at,
                match f.value {
                    FactValue::Number(v) => v,
                    FactValue::Text(_) => 0.0,
                },
            )
        })
        .collect();
    assert_eq!(projection(&points, 0.0, now), None);
    let digest = digest(&[nas], &today, &history, &[], &[], now);
    // 0.25 % a day and no projection: nothing worth a line.
    assert!(digest.hosts[0].quiet, "{:?}", digest.hosts[0].lines);
    // A slow decline that does run out within 180 days is shown even though each day's
    // change is under the tolerance: 600 GB at 5 GB a day is 120 days.
    let (today, history) = shrinking(&host("nas", 2), 600.0, 5.0, now);
    let slow = self::digest(&[host("nas", 2)], &today, &history, &[], &[], now);
    assert!(
        slow.hosts[0].lines[0].contains("full in ~17 weeks"),
        "{:?}",
        slow.hosts[0].lines
    );
    // Rising free space never projects.
    let (today, history) = shrinking(&host("nas", 2), 500.0, -10.0, now);
    let digest = self::digest(&[host("nas", 2)], &today, &history, &[], &[], now);
    assert!(digest.hosts[0].lines[0].contains(", up "));
    assert!(digest.hosts[0].trends[0].projection.is_none());
}

#[test]
fn digest_lists_open_incidents_and_advisories() {
    let now = ts("2026-10-31T09:00:00Z");
    let nas = host("nas", 2);
    let mut incident = open(Severity::Warning, now - SignedDuration::from_hours(5));
    incident = serde_json::from_value({
        let mut v = serde_json::to_value(&incident).unwrap();
        v["host"] = serde_json::to_value(nas.id).unwrap();
        v
    })
    .unwrap();
    let advisory = Advisory {
        id: AdvisoryId::new(),
        kind: AdvisoryKind::StaleImage,
        host: Some(nas.id),
        title: "sonarr image is 200 days old".to_owned(),
        detail: "Pull a newer image.".to_owned(),
        created_at: now - SignedDuration::from_hours(48),
        resolved_at: None,
    };
    let digest = digest(
        &[nas],
        &[],
        &[],
        &[incident],
        std::slice::from_ref(&advisory),
        now,
    );
    assert!(!digest.hosts[0].quiet, "an open incident is not quiet");
    assert_eq!(
        digest.open_incidents[0].1,
        "nas: plex restarted 7 times in 10 minutes (open 5h, warning)"
    );
    assert_eq!(
        digest.advisories[0].title,
        "nas: sonarr image is 200 days old"
    );
    assert_eq!(digest.advisories[0].id, advisory.id);
    let text = render::digest(&digest);
    assert!(text.contains("**Open incidents**") && text.contains("**Advisories**"));
}

#[test]
fn digest_due_once_per_day_after_local_time() {
    let service = DigestService {
        enabled: true,
        time: Time::constant(9, 0, 0, 0),
        tz: sofia(),
    };
    // 09:00 EET is 07:00 UTC in winter.
    assert!(!service.due(ts("2026-11-02T06:59:00Z"), None));
    assert!(service.due(ts("2026-11-02T07:00:00Z"), None));
    let sent = ts("2026-11-02T07:00:30Z");
    assert!(
        !service.due(ts("2026-11-02T07:01:00Z"), Some(sent)),
        "once per day"
    );
    assert!(
        !service.due(ts("2026-11-02T21:59:00Z"), Some(sent)),
        "23:59 local, same day"
    );
    assert!(
        !service.due(ts("2026-11-02T22:30:00Z"), Some(sent)),
        "00:30 local, before 09:00"
    );
    assert!(
        service.due(ts("2026-11-03T07:00:00Z"), Some(sent)),
        "the next day"
    );
    // In summer 09:00 EEST is 06:00 UTC.
    assert!(service.due(ts("2026-07-01T06:00:00Z"), None));
    let off = DigestService {
        enabled: false,
        ..service
    };
    assert!(!off.due(ts("2026-11-03T07:00:00Z"), None));
}

#[test]
fn two_host_digest_rendering() {
    let now = ts("2026-10-31T09:00:00Z");
    let (nas, pi) = (host("nas", 2), host("pi", 1));
    let (mut today, mut history) = shrinking(&nas, 480.0, 41.0 / 7.0, now);
    today.push(fact(&pi, "disk.root.used_pct", "Root used", 41.0, "%", now));
    history.push(fact(
        &pi,
        "disk.root.used_pct",
        "Root used",
        41.0,
        "%",
        now - SignedDuration::from_hours(24),
    ));
    let digest = build_digest(&DigestInputs {
        date: Date::constant(2026, 10, 31),
        hosts: &[pi, nas],
        facts_today: &today,
        facts_history: &history,
        open_incidents: &[],
        advisories: &[],
        tz: &TimeZone::UTC,
        now,
    });
    insta::assert_snapshot!(render::digest(&digest));
}

#[test]
fn ages_growing_with_the_clock_and_sampled_readings_stay_quiet() {
    let now = ts("2026-12-07T09:00:00Z");
    let before = now - SignedDuration::from_hours(16);
    let box_ = host("chuchi", 3);
    let history = vec![
        fact(
            &box_,
            "container.jenkins.image_age_days",
            "Image age of jenkins",
            10.9333,
            "days",
            before,
        ),
        fact(&box_, "system.uptime_days", "uptime", 16.0, "d", before),
        fact(
            &box_,
            "temperature.cpu.max_c",
            "hottest CPU sensor",
            52.0,
            "°C",
            before,
        ),
        fact(
            &box_,
            "memory.available_gib",
            "memory available",
            15.0,
            "GiB",
            before,
        ),
    ];
    let today = vec![
        fact(
            &box_,
            "container.jenkins.image_age_days",
            "Image age of jenkins",
            11.6,
            "days",
            now,
        ),
        fact(&box_, "system.uptime_days", "uptime", 16.6667, "d", now),
        fact(
            &box_,
            "temperature.cpu.max_c",
            "hottest CPU sensor",
            49.0,
            "°C",
            now,
        ),
        fact(
            &box_,
            "memory.available_gib",
            "memory available",
            14.0,
            "GiB",
            now,
        ),
    ];
    let digest = digest(&[box_], &today, &history, &[], &[], now);
    assert!(digest.hosts[0].quiet, "{:?}", digest.hosts[0].lines);
}

#[test]
fn an_image_age_that_went_back_reads_as_a_reset() {
    let now = ts("2026-12-07T09:00:00Z");
    let before = now - SignedDuration::from_hours(16);
    let tyron = host("tyron", 4);
    let label = "Image age of llama-server";
    let key = "container.llama-server.image_age_days";
    let history = vec![fact(&tyron, key, label, 1.4, "days", before)];
    let today = vec![fact(&tyron, key, label, 1.0, "days", now)];
    let digest = digest(&[tyron], &today, &history, &[], &[], now);
    assert_eq!(
        digest.hosts[0].lines,
        ["Image age of llama-server 1 day, reset in the last 16h (was 1.4 days)"]
    );
}

#[test]
fn free_space_in_gib_projects_time_to_full() {
    let now = ts("2026-12-07T09:00:00Z");
    let tyron = host("tyron", 4);
    let key = "disk./mnt/data1.free_gib";
    let history: Vec<DigestFact> = (1..=7)
        .rev()
        .map(|day| {
            let at = now - SignedDuration::from_hours(24 * day);
            fact(
                &tyron,
                key,
                "free on /mnt/data1",
                667.0 + 20.0 * day as f64,
                "GiB",
                at,
            )
        })
        .collect();
    let today = vec![fact(&tyron, key, "free on /mnt/data1", 667.0, "GiB", now)];
    let digest = digest(&[tyron], &today, &history, &[], &[], now);
    let line = &digest.hosts[0].lines[0];
    assert!(line.contains("at this rate"), "{line}");
}

fn on(host: &Host, incident: domovoi_core::Incident) -> domovoi_core::Incident {
    let mut v = serde_json::to_value(&incident).unwrap();
    v["host"] = serde_json::to_value(host.id).unwrap();
    serde_json::from_value(v).unwrap()
}

#[test]
fn expected_fixed_and_info_incidents_are_counted_per_host_not_listed() {
    let now = ts("2026-12-07T09:00:00Z");
    let (kuker, tyron) = (host("kuker", 5), host("tyron", 4));
    let at = now - SignedDuration::from_hours(17);
    let needs_a_look = on(&tyron, open(Severity::Warning, at));
    let mut expected = on(&tyron, open(Severity::Warning, at));
    expected.set_verdict(Some(Verdict::Expected));
    let mut fixed = on(&kuker, open(Severity::Critical, at));
    fixed.set_verdict(Some(Verdict::Fixed));
    let login = on(&tyron, open(Severity::Info, at));
    let mut watched = on(&kuker, open(Severity::Info, at));
    watched.set_verdict(Some(Verdict::Monitor));
    let incidents = [needs_a_look, expected, fixed, login, watched];
    let digest = digest(&[kuker, tyron], &[], &[], &incidents, &[], now);
    assert_eq!(
        digest.open_incidents.len(),
        2,
        "{:?}",
        digest.open_incidents
    );
    assert_eq!(digest.routine_incidents.len(), 3);
    let text = render::digest(&digest);
    assert!(
        text.contains("- 3 more expected, fixed or info only: tyron 2, kuker 1"),
        "{text}"
    );
}
