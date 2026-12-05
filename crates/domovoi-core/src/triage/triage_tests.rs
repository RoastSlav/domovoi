use serde_json::json;

use super::{ActionProposal, ReadTool, ReadToolCall, ToolArgError, TriageReport};
use crate::skill::SkillName;
use crate::verdict::Verdict;

fn report() -> TriageReport {
    TriageReport {
        headline: "plex is crash-looping after an image update".to_owned(),
        summary: "The container restarts every 40 seconds.".to_owned(),
        cause: "The new image needs a config migration.".to_owned(),
        evidence: Vec::new(),
        verdict: Verdict::ActionNeeded,
        next_step: "Roll back to the previous image tag.".to_owned(),
        manual_steps: Vec::new(),
        proposals: Vec::new(),
        details: String::new(),
        related: None,
    }
}

fn proposal() -> ActionProposal {
    ActionProposal {
        skill: SkillName::parse("restart_container").unwrap(),
        args: Default::default(),
        reason: "restart".to_owned(),
    }
}

#[test]
fn triage_report_validation_rejects_long_headline_and_too_many_proposals() {
    assert!(report().validate().is_ok());

    let mut long = report();
    long.headline = "x".repeat(121);
    assert_eq!(long.validate().unwrap_err().field, "headline");

    let mut empty = report();
    empty.headline = String::new();
    assert!(empty.validate().is_err());

    let mut many = report();
    many.proposals = vec![proposal(), proposal(), proposal(), proposal()];
    assert_eq!(many.validate().unwrap_err().field, "proposals");

    let mut long_step = report();
    long_step.next_step = "x".repeat(301);
    assert_eq!(long_step.validate().unwrap_err().field, "next_step");
}

#[test]
fn triage_report_rejects_six_manual_steps() {
    let mut many = report();
    many.manual_steps = vec!["Check the cable".to_owned(); 6];
    assert_eq!(many.validate().unwrap_err().field, "manual_steps");
}

#[test]
fn triage_report_rejects_a_manual_step_over_200_characters() {
    let mut long = report();
    long.manual_steps = vec!["x".repeat(201)];
    assert_eq!(long.validate().unwrap_err().field, "manual_steps");
}

#[test]
fn triage_report_rejects_unknown_fields() {
    let mut value = serde_json::to_value(report()).unwrap();
    assert!(serde_json::from_value::<TriageReport>(value.clone()).is_ok());
    value["approve"] = json!(true);
    assert!(serde_json::from_value::<TriageReport>(value).is_err());

    let nested = json!({
        "headline": "h", "summary": "s", "cause": "c", "verdict": "MONITOR", "next_step": "n",
        "proposals": [{ "skill": "restart_container", "reason": "r", "command": "rm -rf /" }],
    });
    assert!(serde_json::from_value::<TriageReport>(nested).is_err());
}

#[test]
fn tool_names_round_trip() {
    for tool in ReadTool::ALL {
        assert_eq!(ReadTool::from_name(tool.name()), Some(tool));
    }
}

#[test]
fn tool_calls_apply_defaults_and_bounds() {
    let call = ReadToolCall::from_json("docker_logs", json!({ "container": "plex" })).unwrap();
    assert_eq!(
        call,
        ReadToolCall::DockerLogs {
            container: "plex".to_owned(),
            lines: 100
        }
    );
    let bad = [
        ("docker_logs", json!({ "container": "plex", "lines": 501 })),
        ("docker_logs", json!({ "container": "plex", "lines": 0 })),
        ("docker_logs", json!({ "container": "" })),
        ("docker_logs", json!({ "container": "pl\nex" })),
        (
            "docker_logs",
            json!({ "container": "plex", "follow": true }),
        ),
        ("journal", json!({ "since_minutes": 1441 })),
        ("smart_report", json!({ "device": "/etc/passwd" })),
        ("smart_report", json!({ "device": "/dev/../etc/passwd" })),
        ("notes_search", json!({ "query": "x".repeat(201) })),
        ("incident_history", json!({ "limit": 51 })),
        ("host_overview", json!({ "verbose": true })),
        ("host_binary", json!({ "name": "../bin/sh" })),
        ("host_binary", json!({ "name": "ip", "package": "a b" })),
        ("host_binary", json!({ "name": "-rf" })),
        ("run_read_skill", json!({ "skill": "Bad Name" })),
    ];
    for (tool, args) in bad {
        let result = ReadToolCall::from_json(tool, args.clone());
        assert!(
            matches!(result, Err(ToolArgError::InvalidArgs { .. })),
            "{tool} {args} was accepted"
        );
    }
}

#[test]
fn every_tool_accepts_its_minimal_arguments() {
    let minimal = |tool: ReadTool| match tool {
        ReadTool::DockerLogs | ReadTool::DockerInspect => json!({ "container": "plex" }),
        ReadTool::SmartReport => json!({ "device": "/dev/sda" }),
        ReadTool::NotesSearch => json!({ "query": "zfs" }),
        ReadTool::HostBinary => json!({ "name": "ip" }),
        ReadTool::RunReadSkill => json!({ "skill": "zpool_status" }),
        _ => json!(null),
    };
    for tool in ReadTool::ALL {
        let call = ReadToolCall::from_json(tool.name(), minimal(tool)).unwrap();
        assert_eq!(call.tool(), tool);
        let required = tool.json_schema()["required"].as_array().unwrap().len();
        let given = minimal(tool).as_object().map_or(0, |o| o.len());
        assert_eq!(
            required,
            given,
            "{} schema and parser disagree",
            tool.name()
        );
    }
}

#[test]
fn a_report_whose_fields_each_do_their_own_job_has_no_problems() {
    assert!(report().field_problems().is_empty());
}

#[test]
fn repeated_fields_and_shell_commands_in_next_step_are_named() {
    let mut r = report();
    r.cause = r.summary.clone();
    r.next_step = "sudo run the fix by hand".to_owned();
    let problems = r.field_problems();
    assert!(problems.contains(&"cause repeats summary"), "{problems:?}");
    assert!(
        problems.contains(&"next_step is a shell command"),
        "{problems:?}"
    );
    let mut r = report();
    r.next_step = "The container restarts every 40 seconds.".to_owned();
    assert!(
        r.field_problems()
            .contains(&"next_step repeats the problem")
    );
}

/// The four fields of the smartmontools report from the retest, each a paraphrase of the
/// others, with no evidence listed although the cause cites it.
fn paraphrased_report() -> TriageReport {
    let mut r = report();
    r.summary =
        "Expected: the daemon exits at start because no SMART-capable disk is attached.".to_owned();
    r.cause = "No SMART-capable disk is attached to the daemon, so it exits at start. This is                expected on a Raspberry Pi, with consistent historical evidence."
        .to_owned();
    r.next_step =
        "This is expected behavior on a Raspberry Pi without SMART-capable drives.".to_owned();
    r.details = "The daemon exits at start because no SMART-capable disk is attached, which is                  expected on a Raspberry Pi."
        .to_owned();
    r.evidence = Vec::new();
    r
}

#[test]
fn distinct_sections_keep_the_first_of_a_paraphrased_report_only() {
    let r = paraphrased_report();
    assert_eq!(r.distinct_sections(), vec![r.summary.as_str()]);
    let mut r = report();
    r.details = String::new();
    assert_eq!(
        r.distinct_sections(),
        vec![r.summary.as_str(), r.cause.as_str()]
    );
}

#[test]
fn a_report_that_says_the_same_thing_in_four_fields_is_named_for_each() {
    let problems = paraphrased_report().field_problems();
    for expected in [
        "cause repeats summary",
        "next_step repeats the problem",
        "details repeats the problem",
        "cites evidence but lists none",
    ] {
        assert!(
            problems.contains(&expected),
            "{expected} missing: {problems:?}"
        );
    }
}

#[test]
fn a_short_next_step_that_names_the_same_unit_is_not_a_repeat() {
    let mut r = report();
    r.cause = "The nginx container ran out of memory and the kernel killed it.".to_owned();
    r.next_step = "Raise the memory limit of the nginx container.".to_owned();
    r.details = "Checked the restart count and the exit code of the container; both match                  a kill by the memory controller, and the host still has free swap."
        .to_owned();
    assert!(r.field_problems().is_empty(), "{:?}", r.field_problems());
}

#[test]
fn a_command_in_the_middle_of_next_step_is_named() {
    for text in [
        "Run `reboot` now.",
        "First apt install curl, then retry.",
        "Check it, then dnf upgrade openssl.",
        "$ ls /srv",
        "Explain first.\nsudo reboot",
    ] {
        let mut r = report();
        r.next_step = text.to_owned();
        assert!(
            r.field_problems().contains(&"next_step is a shell command"),
            "{text}"
        );
    }
    let mut r = report();
    r.next_step = "Free space on the data volume and look at the backup job.".to_owned();
    assert!(r.field_problems().is_empty());
}

/// The model sees one `request_evidence` schema for every read tool, so that schema has to
/// name each tool's arguments, or the model concludes a tool has none.
#[test]
fn request_evidence_names_the_journal_arguments() {
    let schema = crate::meta::MetaTool::RequestEvidence.json_schema();
    let args = schema["properties"]["args"]["description"]
        .as_str()
        .unwrap();
    assert!(
        args.contains(
            "journal: kernel, lines (1-500), priority (emerg|alert|crit|err|warning|notice|info|debug), since_minutes (1-1440), unit"
        ),
        "{args}"
    );
    assert!(
        args.contains("docker_logs: container*, lines (1-500)"),
        "{args}"
    );
}

#[test]
fn journal_takes_a_priority_from_a_closed_list() {
    let call = ReadToolCall::from_json("journal", json!({ "priority": "err" })).unwrap();
    assert!(matches!(call, ReadToolCall::Journal { priority: Some(ref p), .. } if p == "err"));
    let none = ReadToolCall::from_json("journal", json!({})).unwrap();
    assert!(matches!(none, ReadToolCall::Journal { priority: None, .. }));
    assert!(ReadToolCall::from_json("journal", json!({ "priority": "err; id" })).is_err());
}

#[test]
fn a_blank_optional_argument_counts_as_left_out() {
    let call = ReadToolCall::from_json("journal", serde_json::json!({"unit": "  "})).unwrap();
    assert!(
        matches!(
            call,
            ReadToolCall::Journal {
                unit: None,
                priority: None,
                ..
            }
        ),
        "{call:?}"
    );
}
