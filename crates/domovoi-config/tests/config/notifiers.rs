//! `[notifiers.<name>]`: outgoing JSON webhooks.

use std::io::Write;

use domovoi_config::hub::{NotifierAuth, NotifierKind, NotifierSeverity};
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
    assert_eq!(a.kind, NotifierKind::Webhook, "kind defaults to webhook");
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

const MATRIX: &str = "kind = \"matrix\"\nhomeserver = \"https://matrix.example.org\"\n\
     access_token = { env = \"T\" }\nroom_id = \"!abc123:matrix.example.org\"\n";

fn matrix_env() -> MapEnv {
    env().with("T", "syt_matrix_secret_token")
}

#[test]
fn matrix_notifier_loads_with_its_keys_and_shared_defaults() {
    let (mut config, _) = hub_with(&format!("[notifiers.room]\n{MATRIX}"), &matrix_env()).unwrap();
    let room = &config.notifiers["room"];
    assert_eq!(room.kind, NotifierKind::Matrix);
    assert_eq!(
        room.homeserver.as_deref(),
        Some("https://matrix.example.org")
    );
    assert_eq!(room.room_id.as_deref(), Some("!abc123:matrix.example.org"));
    assert!(room.url.is_none() && room.secret.is_none());
    assert!(room.enabled && room.timeout.as_signed().as_secs() == 15);
    let mut seen = Vec::new();
    config.secrets_mut(&mut |path, _| seen.push(path.to_owned()));
    assert_eq!(
        seen.iter().filter(|p| p.starts_with("notifiers.")).count(),
        1
    );
    assert!(
        seen.contains(&"notifiers.room.access_token".to_owned()),
        "{seen:?}"
    );
    assert!(
        !format!("{config:?}").contains("syt_matrix_secret_token"),
        "Debug never shows the token"
    );
}

#[test]
fn matrix_notifier_requires_homeserver_token_and_room() {
    let errors = hub_with("[notifiers.room]\nkind = \"matrix\"\n", &matrix_env()).unwrap_err();
    for key in ["homeserver", "access_token", "room_id"] {
        assert_issue(&errors, &format!("notifiers.room.{key}"), "required");
    }
    let errors = hub_with(
        &format!(
            "[notifiers.room]\n{}",
            MATRIX.replace("https://matrix.example.org", "ftp://x")
        ),
        &matrix_env(),
    )
    .unwrap_err();
    assert_issue(&errors, "notifiers.room.homeserver", "http or https");
}

#[test]
fn matrix_notifier_refuses_webhook_only_keys_naming_the_kind() {
    let errors = hub_with(
        &format!(
            "[notifiers.room]\n{MATRIX}url = {{ env = \"U\" }}\nauth = \"bearer\"\nsecret = {{ env = \"S\" }}\n"
        ),
        &matrix_env(),
    )
    .unwrap_err();
    for key in ["url", "auth", "secret"] {
        assert_issue(
            &errors,
            &format!("notifiers.room.{key}"),
            "only for kind = \"webhook\"",
        );
    }
    assert_issue(&errors, "notifiers.room.url", "kind is \"matrix\"");
}

#[test]
fn webhook_notifier_refuses_matrix_only_keys_naming_the_kind() {
    let errors = hub_with(
        &format!(
            "[notifiers.hook]\n{URL_ENV}homeserver = \"https://matrix.example.org\"\n\
             access_token = {{ env = \"S\" }}\nroom_id = \"!a:b\"\n"
        ),
        &env(),
    )
    .unwrap_err();
    for key in ["homeserver", "access_token", "room_id"] {
        assert_issue(
            &errors,
            &format!("notifiers.hook.{key}"),
            "only for kind = \"matrix\"",
        );
    }
    assert_issue(&errors, "notifiers.hook.homeserver", "kind is \"webhook\"");
    let missing = hub_with("[notifiers.hook]\n", &env()).unwrap_err();
    assert_issue(&missing, "notifiers.hook.url", "required for a webhook");
}

#[test]
fn matrix_notifier_refuses_a_room_alias_with_a_clear_message() {
    let alias = MATRIX.replace("!abc123:matrix.example.org", "#general:matrix.example.org");
    let errors = hub_with(&format!("[notifiers.room]\n{alias}"), &matrix_env()).unwrap_err();
    assert_issue(
        &errors,
        "notifiers.room.room_id",
        "room alias; use the room id",
    );
    let junk = MATRIX.replace("!abc123:matrix.example.org", "abc123");
    let errors = hub_with(&format!("[notifiers.room]\n{junk}"), &matrix_env()).unwrap_err();
    assert_issue(&errors, "notifiers.room.room_id", "must look like");
    assert!(
        errors
            .iter()
            .all(|e| !e.message.contains("syt_matrix_secret_token")),
        "the token never appears in a message"
    );
}

#[test]
fn missing_stored_access_token_drops_only_that_matrix_notifier() {
    struct Tokens;
    impl StoredSecrets for Tokens {
        fn get(&self, path: &str) -> Option<SecretString> {
            (path == "notifiers.kept.access_token").then(|| SecretString::from("t".to_owned()))
        }
    }
    let room = |name: &str| {
        format!(
            "[notifiers.{name}]\nkind = \"matrix\"\nhomeserver = \"https://m.example.org\"\n\
             access_token = {{ stored = true }}\nroom_id = \"!a:m.example.org\"\n"
        )
    };
    let ui: toml::Table = format!("{}{}", room("kept"), room("lost")).parse().unwrap();
    let layered = load_hub_layered(None, &ui, &Tokens, &env()).unwrap();
    assert_eq!(
        layered.config.notifiers.keys().collect::<Vec<_>>(),
        ["kept"]
    );
    assert!(
        layered
            .issues
            .iter()
            .any(|i| !i.is_error() && i.path == "notifiers.lost.access_token")
    );
}
