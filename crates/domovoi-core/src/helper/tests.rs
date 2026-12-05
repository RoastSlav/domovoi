//! Tests for the helper protocol types and framing.

use uuid::Uuid;

use super::read::{ContainerRef, DeviceRef, DiskRoot};
use super::*;
use crate::identity::{FaultKind, PathFacts, PathFault, PathId, PathKind, RefusalToken};
use crate::isolation::{PlatformRecordState, PlatformTier};
use crate::unit::{UnitId, UnitName};

fn id() -> Uuid {
    Uuid::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef)
}

fn read_requests() -> Vec<HelperRequest> {
    vec![
        HelperRequest::DockerProbe,
        HelperRequest::DockerList,
        HelperRequest::DockerEvents {
            since_secs: 600,
            until_secs: 0,
        },
        HelperRequest::DockerInspect {
            container: ContainerRef::parse("web-1").expect("valid"),
        },
        HelperRequest::DockerLogs {
            container: ContainerRef::parse("web-1").expect("valid"),
            lines: 200,
        },
        HelperRequest::SmartScan,
        HelperRequest::SmartReport {
            device: DeviceRef::parse("/dev/sda").expect("valid"),
        },
        HelperRequest::KernelLog {
            since_minutes: 60,
            lines: 100,
        },
        HelperRequest::NetListeners,
        HelperRequest::DiskUsage {
            root: DiskRoot::Home,
        },
    ]
}

fn every_request() -> Vec<HelperRequest> {
    let mut out = vec![HelperRequest::Health, HelperRequest::Groups];
    out.extend(read_requests());
    out.push(HelperRequest::SafetyAttest {
        nonce: Nonce::from_bytes([0xab; 32]),
    });
    out.push(HelperRequest::SafetyPublicKey);
    out.push(HelperRequest::UnitIdentity {
        name: UnitName::parse("example.service").expect("valid"),
    });
    out.push(HelperRequest::UnitRestart {
        id: UnitId::parse("example.service").expect("valid"),
        identity_hash: "ab".repeat(32).parse().expect("valid"),
    });
    out.push(HelperRequest::ContainerRestart {
        container: ContainerRef::parse(&"ab".repeat(32)).expect("valid"),
    });
    let block = Uuid::nil();
    let source = BlockSource::new("203.0.113.7/32").expect("valid");
    out.push(HelperRequest::FirewallApply {
        block,
        source: source.clone(),
        ttl_s: 600,
        expected_safety: None,
    });
    out.push(HelperRequest::FirewallConfirm {
        block,
        source: source.clone(),
        ttl_s: 600,
        expected_safety: None,
    });
    out.push(HelperRequest::FirewallRollback {
        block,
        source,
        ttl_s: 600,
    });
    out.push(HelperRequest::FirewallListBlocks);
    out
}

fn every_response() -> Vec<HelperResponse> {
    let fault = PathFault {
        id: PathId::HelperDir,
        path: "/var/lib/domovoi-helper".into(),
        found: Some(PathFacts {
            kind: Some(PathKind::Dir),
            symlink: false,
            mode: 0o755,
            uid: 0,
            gid: 0,
        }),
        expected: PathFacts {
            kind: Some(PathKind::Dir),
            symlink: false,
            mode: 0o700,
            uid: 0,
            gid: 0,
        },
        why: FaultKind::Mode,
    };
    vec![
        HelperResponse::Health {
            protocol: HELPER_PROTOCOL,
            build: "0.0.10".into(),
            pid: 42,
        },
        HelperResponse::Groups {
            enabled: vec![HelperGroup::DockerRead, HelperGroup::SafetyAttest],
            ignored: vec![HelperGroup::Nft],
            write_opt_in: false,
            platform_tier: PlatformTier::Blocked,
            platform_record: PlatformRecordState::Missing,
            firewall_selftest: None,
        },
        HelperResponse::Unavailable {
            group: HelperGroup::SmartRead,
            reason: UnavailableReason::NotImplemented,
        },
        HelperResponse::SafetyAttested {
            attestation: SignedAttestation {
                public_key: [7; 32],
                report: b"format=1\n".to_vec(),
                signature: [9; 64],
            },
        },
        HelperResponse::SafetyUnsigned {
            token: UnsignedToken::KeyMissing,
        },
        HelperResponse::SafetyPublicKey {
            public_key: "07".repeat(32),
        },
        HelperResponse::Refused {
            token: RefusalToken::PeerNotAgent,
        },
        HelperResponse::StartRefused {
            token: RefusalToken::HelperStatePermissions,
            faults: vec![fault],
        },
    ]
}

// covers: frame_too_large
#[test]
fn helper_frame_rejects_length_above_cap_before_reading_body() {
    let header = ((MAX_REQUEST_BYTES as u32) + 1).to_be_bytes();
    // Only the header is given: the check cannot depend on any body byte.
    let err = frame_len(header, MAX_REQUEST_BYTES).expect_err("above the cap");
    assert_eq!(err, FrameError::FrameTooLarge(MAX_REQUEST_BYTES + 1));
    assert_eq!(err.token(), RefusalToken::FrameTooLarge);
    assert_eq!(
        frame_len((MAX_REQUEST_BYTES as u32).to_be_bytes(), MAX_REQUEST_BYTES),
        Ok(MAX_REQUEST_BYTES)
    );
    assert_eq!(
        frame_len(u32::MAX.to_be_bytes(), MAX_REQUEST_BYTES).map_err(|e| e.token()),
        Err(RefusalToken::FrameTooLarge)
    );
}

#[test]
fn helper_frame_round_trips_every_request_and_response() {
    for request in every_request() {
        let frame = HelperRequestFrame {
            v: HELPER_PROTOCOL,
            id: id(),
            request,
        };
        let bytes = encode_frame(&frame).expect("encodes");
        let len = frame_len([bytes[0], bytes[1], bytes[2], bytes[3]], MAX_RESPONSE_BYTES)
            .expect("within cap");
        assert_eq!(len, bytes.len() - 4);
        assert_eq!(decode_request(&bytes[4..]), Ok(frame));
    }
    for response in every_response() {
        let frame = HelperResponseFrame {
            v: HELPER_PROTOCOL,
            id: id(),
            response,
        };
        let bytes = encode_frame(&frame).expect("encodes");
        assert_eq!(decode_response(&bytes[4..]), Ok(frame));
    }
}

// covers: unknown_operation
// covers: frame_malformed
// covers: unsupported_version
#[test]
fn decode_request_maps_unknown_op_malformed_and_version() {
    let ok = format!(r#"{{"v":1,"id":"{}","request":{{"op":"health"}}}}"#, id());
    assert!(decode_request(ok.as_bytes()).is_ok());

    let unknown = format!(
        r#"{{"v":1,"id":"{}","request":{{"op":"docker_restart","name":"x"}}}}"#,
        id()
    );
    assert_eq!(
        decode_request(unknown.as_bytes()),
        Err(RefusalToken::UnknownOperation)
    );

    let version = format!(r#"{{"v":2,"id":"{}","request":{{"op":"health"}}}}"#, id());
    assert_eq!(
        decode_request(version.as_bytes()),
        Err(RefusalToken::UnsupportedVersion)
    );

    let extra_field = format!(
        r#"{{"v":1,"id":"{}","request":{{"op":"health","path":"/"}}}}"#,
        id()
    );
    assert_eq!(
        decode_request(extra_field.as_bytes()),
        Err(RefusalToken::FrameMalformed)
    );
    let extra_frame_field = format!(
        r#"{{"v":1,"id":"{}","request":{{"op":"health"}},"x":1}}"#,
        id()
    );
    assert_eq!(
        decode_request(extra_frame_field.as_bytes()),
        Err(RefusalToken::FrameMalformed)
    );
    let bad_nonce = format!(
        r#"{{"v":1,"id":"{}","request":{{"op":"safety_attest","nonce":"AB"}}}}"#,
        id()
    );
    assert_eq!(
        decode_request(bad_nonce.as_bytes()),
        Err(RefusalToken::FrameMalformed)
    );

    for body in [&b"not json"[..], b"[]", b"{}", b"{\"v\":1}", b"\xff\xfe"] {
        assert_eq!(
            decode_request(body),
            Err(RefusalToken::FrameMalformed),
            "{body:?}"
        );
    }
}

#[test]
fn helper_request_has_no_write_or_free_form_variant() {
    // The variant set is pinned: a new variant must extend this list on purpose.
    let ops: Vec<String> = every_request()
        .iter()
        .map(|r| {
            let value = serde_json::to_value(r).expect("serialises");
            value["op"].as_str().expect("tagged").to_owned()
        })
        .collect();
    let mut distinct = ops.clone();
    distinct.dedup();
    assert_eq!(
        distinct,
        [
            "health",
            "groups",
            "docker_probe",
            "docker_list",
            "docker_events",
            "docker_inspect",
            "docker_logs",
            "smart_scan",
            "smart_report",
            "kernel_log",
            "net_listeners",
            "disk_usage",
            "safety_attest",
            "safety_public_key",
            "unit_identity",
            "unit_restart",
            "container_restart",
            "firewall_apply",
            "firewall_confirm",
            "firewall_rollback",
            "firewall_list_blocks"
        ],
        "request variants changed"
    );
    assert_eq!(
        OPERATIONS,
        [
            "health",
            "groups",
            "docker_probe",
            "docker_list",
            "docker_events",
            "docker_inspect",
            "docker_logs",
            "smart_scan",
            "smart_report",
            "kernel_log",
            "net_listeners",
            "safety_attest",
            "safety_public_key",
            "unit_identity",
            "unit_restart",
            "firewall_apply",
            "firewall_confirm",
            "firewall_rollback",
            "firewall_list_blocks",
            "disk_usage",
            "container_restart"
        ]
    );
    // No placeholder operation and no write verb exists.
    for op in [
        "read",
        "docker_restart",
        "docker_stop",
        "docker_kill",
        "docker_create",
        "docker_exec",
        "docker_remove",
    ] {
        let body = format!(r#"{{"v":1,"id":"{}","request":{{"op":"{op}"}}}}"#, id());
        assert_eq!(
            decode_request(body.as_bytes()),
            Err(RefusalToken::UnknownOperation),
            "{op}"
        );
    }
    // The write operations are `unit_restart` (`systemd.write`), `container_restart`
    // (`docker.write`) and the firewall ones; every other operation names no write verb.
    for variant in ops.iter().filter(|v| {
        *v != "unit_restart" && *v != "container_restart" && !v.starts_with("firewall_")
    }) {
        for bad in [
            "restart", "stop", "kill", "create", "exec", "remove", "write", "post",
        ] {
            assert!(!variant.contains(bad), "{variant} names a write verb");
        }
    }
    let writes: Vec<String> = every_request()
        .iter()
        .filter(|r| r.group().is_some_and(HelperGroup::is_write))
        .map(|r| {
            serde_json::to_value(r).expect("serialises")["op"]
                .as_str()
                .expect("op")
                .to_owned()
        })
        .collect();
    assert_eq!(
        writes,
        [
            "unit_restart",
            "container_restart",
            "firewall_apply",
            "firewall_confirm",
            "firewall_rollback",
            "firewall_list_blocks"
        ],
        "only the unit restart, the container restart and the nft group reach a write group"
    );
    // The container restart is the only operation of `docker.write`, and it carries one slot.
    let docker_writes: Vec<&str> = every_request()
        .iter()
        .filter(|r| r.group() == Some(HelperGroup::DockerWrite))
        .map(|_| "container_restart")
        .collect();
    assert_eq!(docker_writes, ["container_restart"]);
    let extra = format!(
        r#"{{"v":1,"id":"{}","request":{{"op":"container_restart","container":"web-1","argv":"x"}}}}"#,
        id()
    );
    assert_eq!(
        decode_request(extra.as_bytes()),
        Err(RefusalToken::FrameMalformed),
        "a container restart carries the container and nothing else"
    );
    // No free-form field type appears in the request definitions.
    let source = include_str!("request.rs");
    for needle in [
        ": String",
        "PathBuf",
        "Vec<String>",
        "Vec<u8>",
        "&str,",
        "OsString",
    ] {
        let hits: Vec<&str> = source.lines().filter(|l| l.contains(needle)).collect();
        assert!(hits.is_empty(), "request.rs has {needle}: {hits:?}");
    }
}

#[test]
fn helper_group_write_set_is_exact() {
    let writes: Vec<HelperGroup> = HelperGroup::ALL
        .iter()
        .copied()
        .filter(|g| g.is_write())
        .collect();
    assert_eq!(
        writes,
        [
            HelperGroup::DockerWrite,
            HelperGroup::SystemdWrite,
            HelperGroup::Nft
        ]
    );
    assert_eq!(HelperGroup::ALL.len(), 10);
    for group in HelperGroup::ALL {
        assert_eq!(HelperGroup::parse(group.as_str()), Some(*group));
        let json = serde_json::to_string(group).expect("serialises");
        assert_eq!(json, format!("\"{}\"", group.as_str()));
    }
    assert_eq!(HelperGroup::parse("docker"), None);
    assert_eq!(HelperGroup::parse("Docker.read"), None);
}

#[test]
fn nonce_requires_64_lowercase_hex() {
    let good = "0123456789abcdef".repeat(4);
    let nonce = Nonce::parse(&good).expect("valid");
    assert_eq!(nonce.to_hex(), good);
    assert_eq!(Nonce::parse(&good.to_uppercase()), Err(NonceError));
    assert_eq!(Nonce::parse(&good[..63]), Err(NonceError));
    assert_eq!(Nonce::parse(&format!("{good}0")), Err(NonceError));
    assert_eq!(Nonce::parse(&"g".repeat(64)), Err(NonceError));
    assert_eq!(Nonce::parse(""), Err(NonceError));
    let json = serde_json::to_string(&nonce).expect("serialises");
    assert_eq!(json, format!("\"{good}\""));
}

#[test]
fn answer_header_allows_a_maximum_size_report_but_a_request_does_not() {
    let wide = (MAX_RESPONSE_BYTES as u32).to_be_bytes();
    assert_eq!(frame_len(wide, MAX_RESPONSE_BYTES), Ok(MAX_RESPONSE_BYTES));
    assert!(frame_len(wide, MAX_REQUEST_BYTES).is_err());
    assert!(
        frame_len(
            ((MAX_RESPONSE_BYTES as u32) + 1).to_be_bytes(),
            MAX_RESPONSE_BYTES
        )
        .is_err()
    );
    // A 64 KiB report as hex, with its key and signature, fits one answer.
    let frame = HelperResponseFrame {
        v: HELPER_PROTOCOL,
        id: id(),
        response: HelperResponse::SafetyAttested {
            attestation: SignedAttestation {
                public_key: [1; 32],
                report: vec![b'a'; 64 * 1024],
                signature: [2; 64],
            },
        },
    };
    let bytes = encode_frame(&frame).expect("encodes");
    assert!(bytes.len() - 4 <= MAX_RESPONSE_BYTES);
}

#[test]
fn signed_attestation_refuses_uppercase_and_wrong_length_hex() {
    let ok = format!(
        r#"{{"public_key":"{}","report":"00","signature":"{}"}}"#,
        "11".repeat(32),
        "22".repeat(64)
    );
    assert!(serde_json::from_str::<SignedAttestation>(&ok).is_ok());
    for bad in [
        ok.replace("\"00\"", "\"0A\""),
        ok.replace(&"11".repeat(32), &"11".repeat(31)),
        ok.replace(&"22".repeat(64), &"2A".repeat(64)),
        ok.replace('}', ",\"extra\":1}"),
    ] {
        assert!(
            serde_json::from_str::<SignedAttestation>(&bad).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn skills_tier_gate_refuses_blocked() {
    for ack in [false, true] {
        assert_eq!(
            skills_tier_gate(PlatformRecordState::Ok, PlatformTier::Blocked, ack),
            Err(SkillsTierRefusal::PlatformBlocked)
        );
    }
}

#[test]
fn skills_tier_gate_needs_ack_on_untested() {
    assert_eq!(
        skills_tier_gate(PlatformRecordState::Ok, PlatformTier::Untested, false),
        Err(SkillsTierRefusal::NeedsAcknowledgement)
    );
    assert_eq!(
        skills_tier_gate(PlatformRecordState::Ok, PlatformTier::Untested, true),
        Ok(())
    );
}

#[test]
fn skills_tier_gate_allows_supported() {
    for ack in [false, true] {
        assert_eq!(
            skills_tier_gate(PlatformRecordState::Ok, PlatformTier::Supported, ack),
            Ok(())
        );
    }
}

#[test]
fn skills_tier_gate_refuses_missing_or_stale_record() {
    for record in [PlatformRecordState::Missing, PlatformRecordState::Stale] {
        for tier in [
            PlatformTier::Supported,
            PlatformTier::Untested,
            PlatformTier::Blocked,
        ] {
            assert_eq!(
                skills_tier_gate(record, tier, true),
                Err(SkillsTierRefusal::PlatformBlocked),
                "{record:?} {tier:?}"
            );
        }
    }
}

#[test]
fn skills_tier_refusal_codes_round_trip() {
    for refusal in [
        SkillsTierRefusal::PlatformBlocked,
        SkillsTierRefusal::NeedsAcknowledgement,
    ] {
        assert_eq!(SkillsTierRefusal::from_code(refusal.code()), Some(refusal));
    }
    assert_eq!(SkillsTierRefusal::from_code("runner_roots_differ"), None);
}
