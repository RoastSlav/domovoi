//! SSH logins, sudo failures, fail2ban and listening ports.

use std::net::IpAddr;
use std::sync::Arc;

use domovoi_checks::framework::{Check, CheckError};
use domovoi_checks::security::{
    Fail2banBans, ListenerGone, Network, NewPorts, SshLogins, SudoFailures, classify_ip,
    parse_accepted, parse_sudo_failure,
};
use domovoi_core::helper::read::{ListenerWire, ReadToken, WireProto};
use domovoi_core::ports::{PrivilegedError, ProcessOutput};
use domovoi_core::{EvidenceValue, Severity};
use domovoi_testkit::{FakePrivilegedReads, PrivilegedCall, PrivilegedScript};
use jiff::SignedDuration;

use crate::harness::{
    Harness, assert_firing, assert_ok, find, is_immediate, number, output, read_fixture, targets,
    text,
};

const JOURNAL: &str = "/usr/bin/journalctl";
const FAIL2BAN: &str = "/usr/bin/fail2ban-client";

fn journal_args<'a>(scope: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec![
        "--no-pager",
        "--output=cat",
        "--show-cursor",
        "--since=-15min",
    ];
    args.extend_from_slice(scope);
    args
}

#[tokio::test]
async fn wan_ssh_login_is_warning_and_lan_is_info() {
    let check = SshLogins::new().unwrap();
    let mut h = Harness::new("proc/ports_base").await;
    h.exec.expect(
        JOURNAL,
        &journal_args(&["--unit", "ssh.service", "--unit", "sshd.service"]),
        output(&read_fixture("journal/ssh.txt")),
    );
    let report = h.run(&check).await;
    assert_eq!(targets(&report), ["alice", "bob", "carol"]);
    assert_firing(&report, "alice", Severity::Info);
    assert_firing(&report, "carol", Severity::Info);
    assert_firing(&report, "bob", Severity::Warning);

    let bob = find(&report, "bob");
    assert_eq!(text(bob, "ip"), "203.0.113.7");
    assert_eq!(text(bob, "method"), "password");
    assert_eq!(text(bob, "network"), "wan");
    assert_eq!(number(bob, "port"), 40022.0);
    assert_eq!(number(bob, "count"), 2.0);
    assert!(is_immediate(bob, &check));
    assert_eq!(text(find(&report, "alice"), "network"), "lan");
    assert_eq!(h.state.get("cursor"), Some("s=ssh;i=10"));

    assert_eq!(
        parse_accepted("Accepted publickey for alice from 10.1.2.3 port 22 ssh2")
            .unwrap()
            .user,
        "alice"
    );
    assert!(parse_accepted("Failed password for root from 1.2.3.4 port 22 ssh2").is_none());
}

#[tokio::test]
async fn sudo_failure_detected() {
    let check = SudoFailures::new().unwrap();
    let mut h = Harness::new("proc/ports_base").await;
    h.exec.expect(
        JOURNAL,
        &journal_args(&["--identifier", "sudo"]),
        output(&read_fixture("journal/sudo.txt")),
    );
    let report = h.run(&check).await;
    assert_eq!(targets(&report), ["dave"]);
    assert_firing(&report, "dave", Severity::Warning);
    assert_eq!(number(find(&report, "dave"), "count"), 2.0);
    assert_eq!(h.state.get("cursor"), Some("s=sudo;i=4"));

    assert_eq!(
        parse_sudo_failure("sudo: frank : 1 incorrect password attempt ; TTY=pts/2"),
        Some("frank".to_owned())
    );
    assert_eq!(
        parse_sudo_failure("erin : TTY=pts/1 ; PWD=/home/erin ; COMMAND=/bin/true"),
        None
    );
}

#[tokio::test]
async fn fail2ban_counts_are_evidence_only() {
    let check = Fail2banBans::new().unwrap();
    let mut h = Harness::new("proc/ports_base")
        .await
        .with_thresholds(serde_json::json!({ "jails": ["sshd"] }));
    let status = read_fixture("systemd/fail2ban_sshd.txt");
    h.exec
        .expect(FAIL2BAN, &["status", "sshd"], output(&status));
    let first = h.run(&check).await;
    assert_ok(&first, "sshd");
    assert_eq!(number(find(&first, "sshd"), "total_banned"), 100.0);
    assert_eq!(number(find(&first, "sshd"), "currently_banned"), 4.0);

    h.advance(SignedDuration::from_mins(5));
    h.exec.expect(
        FAIL2BAN,
        &["status", "sshd"],
        output(&status.replace("Total banned:\t100", "Total banned:\t130")),
    );
    let busy = h.run(&check).await;
    assert_eq!(targets(&busy), ["sshd"]);
    assert_firing(&busy, "sshd", Severity::Info);
    assert_eq!(number(find(&busy, "sshd"), "bans_last_hour"), 30.0);

    // Without jails the check reads nothing.
    let mut h = Harness::new("proc/ports_base").await;
    assert!(h.run(&check).await.observations.is_empty());
    assert!(h.exec.calls().is_empty());
}

#[tokio::test]
async fn every_listener_is_reported_every_run_and_only_the_first_run_is_marked() {
    let check = NewPorts::new().unwrap();
    let mut h = Harness::new("proc/ports_base").await;
    let first = h.run(&check).await;
    assert_eq!(
        targets(&first),
        ["0.0.0.0:22/tcp", "0.0.0.0:53/udp", "[::]:443/tcp"]
    );
    for target in targets(&first) {
        assert_eq!(
            find(&first, target).evidence.get("first_run"),
            Some(&EvidenceValue::Bool(true))
        );
    }

    // Nothing is learned: a quiet run reports the same listeners again, unmarked, so the
    // hub's known conditions are the only list of what is fine.
    h.advance(SignedDuration::from_mins(1));
    let second = h.run(&check).await;
    assert_eq!(targets(&second), targets(&first));
    assert!(
        second
            .observations
            .iter()
            .all(|o| o.evidence.get("first_run").is_none())
    );

    h.use_fs("proc/ports_new");
    h.advance(SignedDuration::from_mins(1));
    let third = h.run(&check).await;
    assert!(targets(&third).contains(&"0.0.0.0:8080/tcp"));
    let obs = find(&third, "0.0.0.0:8080/tcp");
    assert_firing(&third, "0.0.0.0:8080/tcp", Severity::Warning);
    assert!(is_immediate(obs, &check));
    assert_eq!(number(obs, "port"), 8080.0);

    // The listener goes away and comes back: still reported, never forgotten or learned.
    h.use_fs("proc/ports_base");
    h.advance(SignedDuration::from_hours(24 * 30));
    assert!(!targets(&h.run(&check).await).contains(&"0.0.0.0:8080/tcp"));
    h.use_fs("proc/ports_new");
    h.advance(SignedDuration::from_mins(1));
    assert!(targets(&h.run(&check).await).contains(&"0.0.0.0:8080/tcp"));
}

fn owned(proto: WireProto, addr: &str, port: u16, process: &str, pid: u32) -> ListenerWire {
    ListenerWire {
        proto,
        addr: addr.to_owned(),
        port,
        process: Some(process.to_owned()),
        pid: Some(pid),
    }
}

fn helper(listeners: Result<Vec<ListenerWire>, PrivilegedError>) -> Arc<FakePrivilegedReads> {
    Arc::new(FakePrivilegedReads::new(PrivilegedScript {
        listeners,
        ..PrivilegedScript::default()
    }))
}

#[tokio::test]
async fn a_new_listener_names_the_process_that_owns_it_when_the_helper_answers() {
    let check = NewPorts::new().unwrap();
    let mut h = Harness::new("proc/ports_base").await;
    let fake = helper(Ok(vec![
        owned(WireProto::Tcp, "0.0.0.0", 22, "sshd", 812),
        owned(WireProto::Tcp, "*", 443, "nginx", 1290),
    ]));
    h.privileged = Some(fake.clone());
    let report = h.run(&check).await;

    let ssh = find(&report, "0.0.0.0:22/tcp");
    assert_eq!(ssh.summary, "new listener on 0.0.0.0:22/tcp (sshd)");
    assert_eq!(text(ssh, "process"), "sshd");
    assert_eq!(number(ssh, "pid"), 812.0);
    // `ss` prints a dual-stack socket on `*`; the port and protocol still name its owner.
    let web = find(&report, "[::]:443/tcp");
    assert_eq!(web.summary, "new listener on [::]:443/tcp (nginx)");
    // A listener the helper did not name is reported as before.
    let dns = find(&report, "0.0.0.0:53/udp");
    assert_eq!(dns.summary, "new listener on 0.0.0.0:53/udp");
    assert!(dns.evidence.get("process").is_none());
    assert!(dns.evidence.get("pid").is_none());
    assert_eq!(fake.calls(), [PrivilegedCall::NetListeners]);
}

#[tokio::test]
async fn listeners_are_still_reported_when_the_helper_cannot_name_owners() {
    let check = NewPorts::new().unwrap();
    let mut h = Harness::new("proc/ports_base").await;
    h.privileged = Some(helper(Err(PrivilegedError::Failed(ReadToken::ToolMissing))));
    let report = h.run(&check).await;
    assert_eq!(
        targets(&report),
        ["0.0.0.0:22/tcp", "0.0.0.0:53/udp", "[::]:443/tcp"]
    );
    let ssh = find(&report, "0.0.0.0:22/tcp");
    assert_eq!(ssh.summary, "new listener on 0.0.0.0:22/tcp");
    assert!(ssh.evidence.get("process").is_none());
}

#[tokio::test]
async fn a_listener_missing_in_two_runs_in_a_row_is_reported_gone_once() {
    let check = ListenerGone::new().unwrap();
    let mut h = Harness::new("proc/ports_new").await;
    assert!(
        h.run(&check).await.observations.is_empty(),
        "the first run only remembers"
    );

    // 8080 disappears: one missing run proves nothing.
    h.use_fs("proc/ports_base");
    h.advance(SignedDuration::from_mins(1));
    assert!(h.run(&check).await.observations.is_empty());

    h.advance(SignedDuration::from_mins(1));
    let second = h.run(&check).await;
    assert_eq!(targets(&second), ["0.0.0.0:8080/tcp"]);
    assert_firing(&second, "0.0.0.0:8080/tcp", Severity::Warning);
    let gone = find(&second, "0.0.0.0:8080/tcp");
    assert_eq!(number(gone, "runs_absent"), 2.0);
    assert_eq!(number(gone, "port"), 8080.0);
    assert_eq!(text(gone, "proto"), "tcp");
    assert!(is_immediate(gone, &check));
    assert!(
        !check.resolves_itself(),
        "a gone listener never closes by itself"
    );

    // Reported once; later quiet runs say nothing more.
    h.advance(SignedDuration::from_mins(1));
    assert!(h.run(&check).await.observations.is_empty());
}

#[tokio::test]
async fn a_gone_listener_and_its_return_name_the_process_last_seen_on_it() {
    let check = ListenerGone::new().unwrap();
    let mut h = Harness::new("proc/ports_new").await;
    let fake = helper(Ok(vec![owned(
        WireProto::Tcp,
        "0.0.0.0",
        8080,
        "jellyfin",
        4100,
    )]));
    h.privileged = Some(fake.clone());
    h.run(&check).await;

    // 8080 goes away and nothing owns it any more; the name seen before is kept.
    fake.set(PrivilegedScript::default());
    h.use_fs("proc/ports_base");
    h.advance(SignedDuration::from_mins(1));
    h.run(&check).await;
    h.advance(SignedDuration::from_mins(1));
    let report = h.run(&check).await;
    let gone = find(&report, "0.0.0.0:8080/tcp");
    assert_eq!(
        gone.summary,
        "expected listener 0.0.0.0:8080/tcp is gone (jellyfin)"
    );
    assert_eq!(text(gone, "process"), "jellyfin");

    // Back, and the helper cannot answer this time: the remembered name still says what.
    fake.set(PrivilegedScript {
        listeners: Err(PrivilegedError::Failed(ReadToken::ToolMissing)),
        ..PrivilegedScript::default()
    });
    h.use_fs("proc/ports_new");
    h.advance(SignedDuration::from_mins(5));
    let report = h.run(&check).await;
    let back = find(&report, "0.0.0.0:8080/tcp");
    assert!(back.returned);
    assert_eq!(back.summary, "listener 0.0.0.0:8080/tcp is back (jellyfin)");
    assert_eq!(text(back, "process"), "jellyfin");
}

#[tokio::test]
async fn a_gone_listener_without_a_known_owner_reads_as_before() {
    let check = ListenerGone::new().unwrap();
    let mut h = Harness::new("proc/ports_new").await;
    h.run(&check).await;
    h.use_fs("proc/ports_base");
    h.advance(SignedDuration::from_mins(1));
    h.run(&check).await;
    h.advance(SignedDuration::from_mins(1));
    let report = h.run(&check).await;
    let gone = find(&report, "0.0.0.0:8080/tcp");
    assert_eq!(gone.summary, "expected listener 0.0.0.0:8080/tcp is gone");
    assert!(gone.evidence.get("process").is_none());
    assert_eq!(
        h.state
            .get(domovoi_checks::security::listener_gone::OWNERS_STATE),
        Some(""),
        "no owner was ever seen, so none is remembered"
    );
}

#[tokio::test]
async fn a_listener_that_comes_back_in_time_is_not_reported_gone() {
    let check = ListenerGone::new().unwrap();
    let mut h = Harness::new("proc/ports_new").await;
    h.run(&check).await;
    h.use_fs("proc/ports_base");
    assert!(h.run(&check).await.observations.is_empty());
    h.use_fs("proc/ports_new");
    assert!(h.run(&check).await.observations.is_empty());
    h.use_fs("proc/ports_base");
    assert!(
        h.run(&check).await.observations.is_empty(),
        "the count started over"
    );
}

#[tokio::test]
async fn nothing_is_reported_gone_while_a_host_has_just_booted() {
    let check = ListenerGone::new().unwrap();
    let mut h = Harness::new("proc/ports_new").await;
    h.run(&check).await;
    // The host reboots; 8080 is not back yet. Within the grace nothing counts, however long.
    h.use_fs("proc/ports_base_boot");
    for _ in 0..5 {
        h.advance(SignedDuration::from_mins(1));
        assert!(h.run(&check).await.observations.is_empty());
    }
    // It comes back before the grace ends: never reported.
    h.use_fs("proc/ports_new_boot");
    h.advance(SignedDuration::from_mins(1));
    assert!(h.run(&check).await.observations.is_empty());
    h.use_fs("proc/ports_new");
    h.advance(SignedDuration::from_mins(1));
    assert!(h.run(&check).await.observations.is_empty());
}

#[tokio::test]
async fn a_listener_still_missing_after_the_boot_grace_is_gone_and_its_return_resolves() {
    let check = ListenerGone::new().unwrap();
    let mut h = Harness::new("proc/ports_new").await;
    h.run(&check).await;
    h.use_fs("proc/ports_base_boot");
    h.advance(SignedDuration::from_mins(1));
    assert!(h.run(&check).await.observations.is_empty());
    // The grace is over and 8080 is still missing: it must stay missing two more runs.
    h.use_fs("proc/ports_base");
    h.advance(SignedDuration::from_mins(1));
    assert!(h.run(&check).await.observations.is_empty());
    h.advance(SignedDuration::from_mins(1));
    let gone = h.run(&check).await;
    assert_firing(&gone, "0.0.0.0:8080/tcp", Severity::Warning);

    // It comes back: reported as returned, which resolves the incident, and only once.
    h.use_fs("proc/ports_new");
    h.advance(SignedDuration::from_hours(5));
    let back = h.run(&check).await;
    assert_eq!(targets(&back), ["0.0.0.0:8080/tcp"]);
    let obs = find(&back, "0.0.0.0:8080/tcp");
    assert!(!obs.firing && obs.returned, "a return, not a new firing");
    h.advance(SignedDuration::from_mins(1));
    assert!(h.run(&check).await.observations.is_empty());
}

#[tokio::test]
async fn a_listener_back_after_a_week_is_not_reported_as_returned() {
    let check = ListenerGone::new().unwrap();
    let mut h = Harness::new("proc/ports_new").await;
    h.run(&check).await;
    h.use_fs("proc/ports_base");
    h.run(&check).await;
    assert_eq!(targets(&h.run(&check).await), ["0.0.0.0:8080/tcp"]);
    h.advance(SignedDuration::from_hours(8 * 24));
    h.run(&check).await;
    h.use_fs("proc/ports_new");
    assert!(
        h.run(&check).await.observations.is_empty(),
        "forgotten: a person closes an incident that old"
    );
}

#[tokio::test]
async fn unreadable_listener_tables_never_report_everything_gone() {
    let check = ListenerGone::new().unwrap();
    let mut h = Harness::new("proc/ports_base").await;
    h.run(&check).await;
    // No table can be read: the run fails and the memory of what was listening stays.
    h.use_fs("proc/no_route");
    for _ in 0..3 {
        h.advance(SignedDuration::from_mins(1));
        assert!(h.try_run(&check).await.is_err());
    }
    h.use_fs("proc/ports_base");
    h.advance(SignedDuration::from_mins(1));
    assert!(h.run(&check).await.observations.is_empty());
}

#[tokio::test]
async fn listeners_skip_loopback_and_ephemeral_udp() {
    let found = domovoi_checks::security::ports::listeners(&domovoi_testkit::FixtureHostFs::new(
        crate::harness::fixture("proc/ports_base"),
    ))
    .await;
    let names: Vec<String> = found.iter().map(ToString::to_string).collect();
    assert_eq!(names, ["0.0.0.0:22/tcp", "0.0.0.0:53/udp", "[::]:443/tcp"]);
}

#[test]
fn ip_classification_table() {
    let cases = [
        ("10.0.0.1", Network::Lan),
        ("172.16.5.4", Network::Lan),
        ("172.32.0.1", Network::Wan),
        ("192.168.1.20", Network::Lan),
        ("127.0.0.1", Network::Lan),
        ("169.254.10.1", Network::Lan),
        ("100.64.0.1", Network::Lan),
        ("100.127.255.254", Network::Lan),
        ("100.128.0.1", Network::Wan),
        ("8.8.8.8", Network::Wan),
        ("203.0.113.7", Network::Wan),
        ("::1", Network::Lan),
        ("fe80::1", Network::Lan),
        ("fd12:3456::7", Network::Lan),
        ("fc00::1", Network::Lan),
        ("::ffff:192.168.1.5", Network::Lan),
        ("::ffff:8.8.4.4", Network::Wan),
        ("2001:db8::1", Network::Wan),
        ("2a00:1450:4001::200e", Network::Wan),
    ];
    for (ip, expected) in cases {
        let parsed: IpAddr = ip.parse().unwrap();
        assert_eq!(classify_ip(parsed), expected, "{ip}");
    }
}

/// What journalctl does for an account outside `systemd-journal`: exit 0, its own lines
/// only, and a hint on the error output.
fn refused() -> ProcessOutput {
    ProcessOutput {
        stderr: "Hint: You are currently not seeing messages from other users and the system.\n"
            .to_owned(),
        ..output("-- No entries --\n")
    }
}

#[tokio::test]
async fn a_journal_check_on_an_account_without_access_fails_and_says_why() {
    let ssh = SshLogins::new().unwrap();
    let sudo = SudoFailures::new().unwrap();
    let scopes: [(&dyn Check, &[&str]); 2] = [
        (&ssh, &["--unit", "ssh.service", "--unit", "sshd.service"]),
        (&sudo, &["--identifier", "sudo"]),
    ];
    for (check, scope) in scopes {
        let mut h = Harness::new("proc/ports_base").await;
        h.exec.expect(JOURNAL, &journal_args(scope), refused());
        let err = h.try_run(check).await.unwrap_err();
        assert!(matches!(err, CheckError::JournalUnreadable(_)), "{err:?}");
        assert!(err.to_string().contains("systemd-journal"), "{err}");
        assert_eq!(h.state.get("cursor"), None, "no line is skipped");
    }
}

#[tokio::test]
async fn a_failed_journalctl_is_not_a_quiet_journal() {
    let check = SudoFailures::new().unwrap();
    let mut h = Harness::new("proc/ports_base").await;
    h.exec.expect(
        JOURNAL,
        &journal_args(&["--identifier", "sudo"]),
        ProcessOutput {
            exit_code: Some(1),
            stderr: "Failed to open journal".to_owned(),
            ..ProcessOutput::default()
        },
    );
    let err = h.try_run(&check).await.unwrap_err();
    assert!(err.to_string().contains("Failed to open journal"), "{err}");
}
