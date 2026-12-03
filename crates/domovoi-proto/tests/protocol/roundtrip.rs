use domovoi_proto::messages::{ErrorMessage, Ping};
use domovoi_proto::{MAX_FRAME_BYTES, Message, ProtoError, decode, encode};

use crate::samples::{self, T0, request_id};

#[test]
fn every_message_kind_round_trips() {
    let mut messages = samples::all();
    let kinds: Vec<&str> = messages.iter().map(Message::kind).collect();
    assert_eq!(
        kinds,
        Message::KINDS,
        "samples must cover every kind, in order"
    );
    messages.push(samples::skill_success());
    messages.push(samples::contain_verified());
    messages.push(samples::contain_unverified());

    for (n, message) in messages.into_iter().enumerate() {
        let id = request_id(n as u128);
        let reply_to = (n % 2 == 0).then(|| request_id(1000));
        let frame = encode(&message, id, reply_to).unwrap();
        let decoded = decode(&frame).unwrap();
        assert_eq!(decoded.id, id);
        assert_eq!(decoded.reply_to, reply_to);
        assert_eq!(decoded.message, message, "{}", message.kind());
    }
}

#[test]
fn unknown_kind_decodes_as_unknown() {
    let frame = format!(
        r#"{{"v":1,"id":"{}","kind":"teleport","payload":{{"to":"mars"}}}}"#,
        request_id(1)
    );
    let decoded = decode(&frame).unwrap();
    assert_eq!(
        decoded.message,
        Message::Unknown {
            kind: "teleport".to_owned()
        }
    );
    assert_eq!(decoded.message.kind(), "teleport");
}

#[test]
fn unknown_fields_are_ignored() {
    let frame = format!(
        r#"{{"v":1,"id":"{}","kind":"ping","trace":"x","payload":{{"at":"2023-11-14T22:13:20Z","extra":[1,2]}}}}"#,
        request_id(1)
    );
    let decoded = decode(&frame).unwrap();
    assert_eq!(decoded.message, Message::Ping(Ping { at: T0 }));
}

#[test]
fn oversized_frame_is_rejected() {
    let frame = " ".repeat(MAX_FRAME_BYTES + 1);
    assert_eq!(
        decode(&frame),
        Err(ProtoError::FrameTooLarge {
            len: MAX_FRAME_BYTES + 1
        })
    );
    let big = Message::from(ErrorMessage {
        code: "x".to_owned(),
        message: "a".repeat(MAX_FRAME_BYTES),
    });
    assert!(matches!(
        encode(&big, request_id(1), None),
        Err(ProtoError::FrameTooLarge { .. })
    ));
}

#[test]
fn other_major_is_rejected() {
    let frame = format!(
        r#"{{"v":2,"id":"{}","kind":"ping","payload":{{"at":"2023-11-14T22:13:20Z"}}}}"#,
        request_id(1)
    );
    assert_eq!(decode(&frame), Err(ProtoError::UnsupportedMajor { v: 2 }));

    // A hello with an otherwise valid payload is refused at the envelope, before the
    // payload is parsed: a peer on another major is never authenticated.
    let hello = samples::all()
        .into_iter()
        .find(|message| message.kind() == "hello")
        .expect("the samples include a hello");
    let frame = encode(&hello, request_id(1), None).unwrap();
    let frame = frame.replacen("\"v\":1", "\"v\":2", 1);
    assert_eq!(decode(&frame), Err(ProtoError::UnsupportedMajor { v: 2 }));
}

#[test]
fn malformed_envelope_is_rejected() {
    assert!(matches!(decode("not json"), Err(ProtoError::Malformed(_))));
    assert!(matches!(
        decode(r#"{"v":1,"kind":"ping"}"#),
        Err(ProtoError::Malformed(_))
    ));
}

#[test]
fn bad_payload_names_kind() {
    let frame = format!(
        r#"{{"v":1,"id":"{}","kind":"signals_ack","payload":{{"up_to":1}}}}"#,
        request_id(1)
    );
    match decode(&frame) {
        Err(ProtoError::InvalidPayload { kind, reason }) => {
            assert_eq!(kind, "signals_ack");
            assert!(reason.contains("up_to_seq"), "{reason}");
        }
        other => panic!("expected InvalidPayload, got {other:?}"),
    }
}

#[test]
fn wrong_length_base64_is_rejected() {
    let frame = format!(
        r#"{{"v":1,"id":"{}","kind":"challenge","payload":{{"nonce":"AAAA"}}}}"#,
        request_id(1)
    );
    match decode(&frame) {
        Err(ProtoError::InvalidPayload { reason, .. }) => {
            assert!(reason.contains("expected 32 bytes"), "{reason}");
        }
        other => panic!("expected InvalidPayload, got {other:?}"),
    }
}

#[test]
fn run_tool_call_is_revalidated() {
    let frame = format!(
        r#"{{"v":1,"id":"{}","kind":"run_tool","payload":{{"call":{{"tool":"docker_logs","container":"pg","lines":100000}},"deadline":"2023-11-14T22:14:50Z"}}}}"#,
        request_id(1)
    );
    assert!(matches!(
        decode(&frame),
        Err(ProtoError::InvalidPayload { kind, .. }) if kind == "run_tool"
    ));
}

#[test]
fn unknown_failure_code_still_decodes() {
    let frame = format!(
        r#"{{"v":1,"id":"{}","kind":"reject","payload":{{"reason":{{"code":"quota_exceeded"}}}}}}"#,
        request_id(1)
    );
    let decoded = decode(&frame).unwrap();
    assert_eq!(decoded.message.kind(), "reject");
}

#[test]
fn deadline_and_timestamps_serialize_as_rfc3339() {
    let frame = encode(&Message::Ping(Ping { at: T0 }), request_id(1), None).unwrap();
    assert!(frame.contains(r#""at":"2023-11-14T22:13:20Z""#), "{frame}");
    let run_check = &samples::all()[Message::KINDS
        .iter()
        .position(|k| *k == "run_check")
        .unwrap()];
    let frame = encode(run_check, request_id(2), None).unwrap();
    assert!(
        frame.contains(r#""deadline":"2023-11-14T22:14:50Z""#),
        "{frame}"
    );
}

#[test]
fn enroll_token_is_not_in_debug_output() {
    let enroll = &samples::all()[0];
    assert!(!format!("{enroll:?}").contains("dmv_enroll_0123456789abcdef"));
}

#[test]
fn encoded_frames_keep_envelope_order_and_sorted_payload_keys() {
    let mut messages = samples::all();
    messages.push(samples::skill_success());
    messages.push(samples::contain_verified());
    for (n, message) in messages.into_iter().enumerate() {
        let reply_to = (n % 2 == 1).then(|| request_id(1000));
        let frame = encode(&message, request_id(n as u128), reply_to).unwrap();
        // Re-encoding through a JSON value tree sorts every payload key; the envelope keeps
        // its field order. The frame must already be in exactly that form.
        let envelope: domovoi_proto::Envelope = serde_json::from_str(&frame).unwrap();
        assert_eq!(
            serde_json::to_string(&envelope).unwrap(),
            frame,
            "{}",
            message.kind()
        );
    }
    let frame = encode(
        &Message::Ping(Ping { at: T0 }),
        request_id(1),
        Some(request_id(2)),
    )
    .unwrap();
    assert_eq!(
        frame,
        format!(
            r#"{{"v":1,"id":"{}","kind":"ping","reply_to":"{}","payload":{{"at":"2023-11-14T22:13:20Z"}}}}"#,
            request_id(1),
            request_id(2)
        )
    );
}

#[test]
fn decode_errors_keep_their_exact_text() {
    let id = request_id(1);
    let cases = [
        "\"str\"".to_owned(),
        "[1]".to_owned(),
        "{\"v\":1}".to_owned(),
        format!(r#"{{"v":1,"id":"{id}","kind":"ping"}}"#),
        format!(r#"{{"v":1,"id":"{id}","kind":"ping","payload":null}}"#),
        format!(r#"{{"v":1,"id":"{id}","kind":"ping","payload":"x"}}"#),
        format!(r#"{{"v":1,"id":"{id}","kind":"ping","payload":{{"at":5}}}}"#),
        format!(r#"{{"v":1,"id":"{id}","kind":"ping","payload":{{}}}}"#),
        format!(r#"{{"v":1,"id":"{id}","kind":"signals_ack","payload":{{"up_to_seq":-1}}}}"#),
        format!(r#"{{"v":1,"id":"{id}","kind":"signals_ack","payload":{{"up_to_seq":1.5}}}}"#),
        format!(r#"{{"v":1,"id":"{id}","kind":"signals_ack","payload":[1]}}"#),
        format!(r#"{{"v":1,"id":"{id}","kind":"teleport"}}"#),
        format!(r#"{{"v":1,"id":"{id}","kind":"ping","payload":{{"at":"2023-11-14T22:13:20Z"}}"#),
    ];
    let got: Vec<String> = cases
        .iter()
        .map(|frame| match decode(frame) {
            Ok(decoded) => format!("ok {}", decoded.message.kind()),
            Err(err) => err.to_string(),
        })
        .collect();
    let want = [
        "malformed envelope: invalid type: string \"str\", expected struct Envelope at line 1 column 5",
        "malformed envelope: invalid length 1, expected struct Envelope with 5 elements at line 1 column 3",
        "malformed envelope: missing field `id` at line 1 column 7",
        "invalid `ping` payload: invalid type: null, expected struct Ping",
        "invalid `ping` payload: invalid type: null, expected struct Ping",
        "invalid `ping` payload: invalid type: string \"x\", expected struct Ping",
        "invalid `ping` payload: invalid type: integer `5`, expected a timestamp string",
        "invalid `ping` payload: missing field `at`",
        "invalid `signals_ack` payload: invalid value: integer `-1`, expected u64",
        "invalid `signals_ack` payload: invalid type: floating point `1.5`, expected u64",
        "ok signals_ack",
        "ok teleport",
        "malformed envelope: EOF while parsing an object at line 1 column 104",
    ];
    assert_eq!(got, want);
}
