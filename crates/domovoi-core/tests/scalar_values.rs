//! Evidence, digest fact and plan argument values read every JSON kind the same way: the same
//! variant for each accepted input and the same error for each refused one.

use domovoi_core::FactValue;
use domovoi_core::meta::ArgValue;
use domovoi_core::signal::EvidenceValue;

/// Every JSON kind, with the boundaries between integer and float handling.
const INPUTS: [&str; 16] = [
    r#""text""#,
    r#""esc\"aped""#,
    "0",
    "-5",
    "42",
    "9223372036854775807",
    "9223372036854775808",
    "18446744073709551615",
    "-9223372036854775808",
    "1.5",
    "-0.0",
    "1e3",
    "true",
    "null",
    "[1]",
    r#"{"a":1}"#,
];

fn read<T: serde::de::DeserializeOwned + std::fmt::Debug>(json: &str) -> String {
    match serde_json::from_str::<T>(json) {
        Ok(value) => format!("{value:?}"),
        // The position suffix is incidental; the message is the contract.
        Err(err) => {
            let text = err.to_string();
            match text.split_once(" at line ") {
                Some((message, _)) => message.to_owned(),
                None => text,
            }
        }
    }
}

fn read_all<T: serde::de::DeserializeOwned + std::fmt::Debug>() -> Vec<String> {
    INPUTS.iter().map(|json| read::<T>(json)).collect()
}

#[test]
fn evidence_values_read_every_json_kind_into_the_same_variant() {
    let no = "data did not match any variant of untagged enum EvidenceValue";
    assert_eq!(
        read_all::<EvidenceValue>(),
        [
            "Text(\"text\")",
            "Text(\"esc\\\"aped\")",
            "Int(0)",
            "Int(-5)",
            "Int(42)",
            "Int(9223372036854775807)",
            "Float(9.223372036854776e18)",
            "Float(1.8446744073709552e19)",
            "Int(-9223372036854775808)",
            "Float(1.5)",
            "Float(-0.0)",
            "Float(1000.0)",
            "Bool(true)",
            no,
            no,
            no,
        ]
    );
}

#[test]
fn fact_values_read_every_json_kind_into_the_same_variant() {
    let no = "data did not match any variant of untagged enum FactValue";
    assert_eq!(
        read_all::<FactValue>(),
        [
            "Text(\"text\")",
            "Text(\"esc\\\"aped\")",
            "Number(0.0)",
            "Number(-5.0)",
            "Number(42.0)",
            "Number(9.223372036854776e18)",
            "Number(9.223372036854776e18)",
            "Number(1.8446744073709552e19)",
            "Number(-9.223372036854776e18)",
            "Number(1.5)",
            "Number(-0.0)",
            "Number(1000.0)",
            no,
            no,
            no,
            no,
        ]
    );
}

#[test]
fn plan_argument_values_read_every_json_kind_into_the_same_variant() {
    let no = "data did not match any variant of untagged enum ArgValue";
    assert_eq!(
        read_all::<ArgValue>(),
        [
            "Text(\"text\")",
            "Text(\"esc\\\"aped\")",
            "Int(0)",
            "Int(-5)",
            "Int(42)",
            "Int(9223372036854775807)",
            no,
            no,
            "Int(-9223372036854775808)",
            no,
            no,
            no,
            "Flag(true)",
            no,
            no,
            no,
        ]
    );
}

#[test]
fn scalar_values_in_a_map_keep_the_error_and_the_values() {
    let evidence: domovoi_core::signal::Evidence =
        serde_json::from_str(r#"{"a":"x","b":2,"c":2.5,"d":false}"#).unwrap();
    assert_eq!(
        serde_json::to_string(&evidence).unwrap(),
        r#"{"a":"x","b":2,"c":2.5,"d":false}"#
    );
    let err = serde_json::from_str::<domovoi_core::signal::Evidence>(r#"{"a":null}"#)
        .unwrap_err()
        .to_string();
    assert_eq!(
        err,
        "data did not match any variant of untagged enum EvidenceValue at line 1 column 10"
    );
}

/// The derived untagged readers the hand-written ones replace, kept as the reference.
mod reference {
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    pub enum EvidenceValue {
        Text(String),
        Int(i64),
        Float(f64),
        Bool(bool),
    }

    impl From<EvidenceValue> for domovoi_core::signal::EvidenceValue {
        fn from(value: EvidenceValue) -> Self {
            match value {
                EvidenceValue::Text(v) => Self::Text(v),
                EvidenceValue::Int(v) => Self::Int(v),
                EvidenceValue::Float(v) => Self::Float(v),
                EvidenceValue::Bool(v) => Self::Bool(v),
            }
        }
    }

    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    pub enum FactValue {
        Number(f64),
        Text(String),
    }

    impl From<FactValue> for domovoi_core::FactValue {
        fn from(value: FactValue) -> Self {
            match value {
                FactValue::Number(v) => Self::Number(v),
                FactValue::Text(v) => Self::Text(v),
            }
        }
    }

    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    pub enum ArgValue {
        Text(String),
        Int(i64),
        Flag(bool),
    }

    impl From<ArgValue> for domovoi_core::meta::ArgValue {
        fn from(value: ArgValue) -> Self {
            match value {
                ArgValue::Text(v) => Self::Text(v),
                ArgValue::Int(v) => Self::Int(v),
                ArgValue::Flag(v) => Self::Flag(v),
            }
        }
    }
}

type Map<T> = std::collections::BTreeMap<String, T>;

/// What reading `json` gives with our reader and with the reference, as text.
fn both<O, R>(json: &str) -> (String, String)
where
    O: serde::de::DeserializeOwned + std::fmt::Debug,
    R: serde::de::DeserializeOwned + Into<O>,
{
    let ours = match serde_json::from_str::<O>(json) {
        Ok(value) => format!("{value:?}"),
        Err(err) => err.to_string(),
    };
    let theirs = match serde_json::from_str::<R>(json) {
        Ok(value) => format!("{:?}", value.into()),
        Err(err) => err.to_string(),
    };
    (ours, theirs)
}

/// The same, with the value under a key of a map, so errors carry the map's position.
fn both_in_map<O, R>(json: &str) -> (String, String)
where
    O: serde::de::DeserializeOwned + std::fmt::Debug,
    R: serde::de::DeserializeOwned + Into<O>,
{
    let ours = match serde_json::from_str::<Map<O>>(json) {
        Ok(value) => format!("{value:?}"),
        Err(err) => err.to_string(),
    };
    let theirs = match serde_json::from_str::<Map<R>>(json) {
        Ok(value) => {
            let value: Map<O> = value.into_iter().map(|(k, v)| (k, v.into())).collect();
            format!("{value:?}")
        }
        Err(err) => err.to_string(),
    };
    (ours, theirs)
}

#[test]
fn scalar_values_match_the_derived_untagged_reader_including_error_positions() {
    let mut inputs: Vec<String> = INPUTS.iter().map(|s| (*s).to_owned()).collect();
    inputs.extend(
        [
            "[1, [2], {\"x\": null}]",
            "{\"a\": [1, 2], \"b\": {}}",
            " \"\\u00e9\" ",
        ]
        .map(str::to_owned),
    );
    for json in &inputs {
        let nested = format!("{{\"k\": {json} , \"z\": 1}}");
        for (ours, theirs) in [
            both::<EvidenceValue, reference::EvidenceValue>(json),
            both::<FactValue, reference::FactValue>(json),
            both::<ArgValue, reference::ArgValue>(json),
            both_in_map::<EvidenceValue, reference::EvidenceValue>(&nested),
            both_in_map::<FactValue, reference::FactValue>(&nested),
            both_in_map::<ArgValue, reference::ArgValue>(&nested),
        ] {
            assert_eq!(ours, theirs, "{json}");
        }
    }
}
