//! `[notifiers.<name>]`: outgoing JSON webhooks.

use std::io::Write;

use domovoi_config::hub::{NotifierAuth, NotifierSeverity};
use domovoi_config::{MapEnv, NoStoredSecrets, Secrets, StoredSecrets, load_hub_layered};
use secrecy::SecretString;

use crate::helpers::{assert_issue, hub_with};

const URL_ENV: &str = "url = { env = \"U\" }\n";

fn env() -> MapEnv {
    MapEnv::new()
        .with("U", "https://ntfy.example.net/domovoi")
        .with("S", "shared-secret")
}

#[test]
fn notifier_validation_errors_name_toml_path() {
    let env = env().with("BAD", "ftp://example.net/x");
    let errors = hub_with(
        &format!(
            "[notifiers.\"My Hook\"]\n{URL_ENV}\n\
             [notifiers.bad_url]\nurl = {{ env = \"BAD\" }}\n\
             [notifiers.slow]\n{URL_ENV}timeout = \"2m\"\n\
             [notifiers.unused]\n{URL_ENV}secret = {{ env = \"S\" }}\n"
        ),
        &env,
    )
    .unwrap_err();
    assert_issue(&errors, "notifiers.My Hook", "notifier names");
    assert_issue(&errors, "notifiers.bad_url.url", "http or https");
    assert_issue(&errors, "notifiers.slow.timeout", "\"1s\" and \"60s\"");
    assert_issue(&errors, "notifiers.unused.secret", "auth = \"none\"");
    assert!(
        errors.iter().all(|e| !e.message.contains("ftp://")),
        "the URL never appears in a message"
    );
}

#[test]
fn notifier_secret_required_for_bearer_and_hmac() {
    for auth in ["bearer", "hmac"] {
        let errors = hub_with(
            &format!("[notifiers.a]\n{URL_ENV}auth = \"{auth}\"\n"),
            &env(),
        )
        .unwrap_err();
        assert_issue(&errors, "notifiers.a.secret", "required");
        let ok = hub_with(
            &format!("[notifiers.a]\n{URL_ENV}auth = \"{auth}\"\nsecret = {{ env = \"S\" }}\n"),
            &env(),
        );
        assert!(ok.is_ok(), "{auth}: {ok:?}");
    }
    let (config, _) = hub_with(&format!("[notifiers.a]\n{URL_ENV}"), &env()).unwrap();
    let a = &config.notifiers["a"];
    assert_eq!(a.auth, NotifierAuth::None);
    assert!(a.enabled && !a.allow_http && a.min_severity.is_none());
    assert_eq!(a.timeout.as_signed().as_secs(), 15);
}

#[test]
fn notifier_secrets_are_visited() {
    let (mut config, _) = hub_with(
        &format!(
            "[notifiers.ntfy]\n{URL_ENV}auth = \"bearer\"\nsecret = {{ env = \"S\" }}\n\
             min_severity = \"warning\"\n"
        ),
        &env(),
    )
    .unwrap();
    assert_eq!(
        config.notifiers["ntfy"].min_severity,
        Some(NotifierSeverity::Warning)
    );
    let mut seen = Vec::new();
    config.secrets_mut(&mut |path, _| seen.push(path.to_owned()));
    assert!(seen.contains(&"notifiers.ntfy.url".to_owned()), "{seen:?}");
    assert!(
        seen.contains(&"notifiers.ntfy.secret".to_owned()),
        "{seen:?}"
    );
    assert!(!format!("{config:?}").contains("shared-secret"));
}

struct Stored;

impl StoredSecrets for Stored {
    fn get(&self, path: &str) -> Option<SecretString> {
        let value = match path {
            "notifiers.kept.url" => "https://hooks.example.net/kept",
            "notifiers.kept.secret" => "stored-value",
            _ => return None,
        };
        Some(SecretString::from(value.to_owned()))
    }
}

#[test]
fn missing_stored_secret_drops_only_that_notifier() {
    let ui: toml::Table = "[notifiers.kept]\nurl = { stored = true }\nauth = \"bearer\"\nsecret = { stored = true }\n\
         [notifiers.lost]\nurl = { stored = true }\nauth = \"hmac\"\nsecret = { stored = true }\n\
         [notifiers.plain]\nurl = { env = \"U\" }\n"
        .parse()
        .unwrap();
    let layered = load_hub_layered(None, &ui, &Stored, &env()).unwrap();
    let names: Vec<_> = layered.config.notifiers.keys().cloned().collect();
    assert_eq!(names, ["kept", "plain"]);
    for path in ["notifiers.lost.url", "notifiers.lost.secret"] {
        assert!(
            layered
                .issues
                .iter()
                .any(|i| !i.is_error() && i.path == path),
            "{path}: {:#?}",
            layered.issues
        );
    }
    let alone = load_hub_layered(None, &ui, &NoStoredSecrets, &env()).unwrap();
    assert_eq!(alone.config.notifiers.keys().collect::<Vec<_>>(), ["plain"]);
}

#[test]
fn notifiers_layer_from_env_and_file() {
    let ui: toml::Table =
        "[notifiers.ntfy]\nurl = { env = \"U\" }\ntimeout = \"20s\"\nenabled = true\n"
            .parse()
            .unwrap();
    let mut file = tempfile::NamedTempFile::new().unwrap();
    write!(
        file,
        "[notifiers.ntfy]\ntimeout = \"30s\"\nmin_severity = \"critical\"\n"
    )
    .unwrap();
    let env = env()
        .with("DOMOVOI_NOTIFIERS__NTFY__ENABLED", "false")
        .with("DOMOVOI_NOTIFIERS__NTFY__ALLOW_HTTP", "true");
    let layered = load_hub_layered(Some(file.path()), &ui, &NoStoredSecrets, &env).unwrap();
    let ntfy = &layered.config.notifiers["ntfy"];
    assert_eq!(
        ntfy.timeout.as_signed().as_secs(),
        30,
        "the file outranks the UI"
    );
    assert_eq!(ntfy.min_severity, Some(NotifierSeverity::Critical));
    assert!(!ntfy.enabled, "the environment outranks the file");
    assert!(ntfy.allow_http);
}
