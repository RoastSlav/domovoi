use crate::helpers::{AGENT, agent, agent_errors, assert_issue, hub, hub_errors, hub_with};
use domovoi_config::MapEnv;

#[test]
fn retention_values_outside_one_to_3650_are_rejected_with_their_path() {
    let errors = hub_errors("[retention]\nsignals_days = 0\n");
    assert_issue(&errors, "retention.signals_days", "must be 1 to 3650 days");
    let errors = hub_errors("[retention]\nsignals_days = 3651\n");
    assert_issue(&errors, "retention.signals_days", "must be 1 to 3650 days");
}

#[test]
fn backup_keep_pre_migrate_must_be_at_least_one() {
    let errors = hub_errors("[backup]\nkeep_pre_migrate = 0\n");
    assert_issue(&errors, "backup.keep_pre_migrate", "must be at least 1");
}

#[test]
fn hub_url_must_use_wss() {
    let errors = agent_errors("[agent]\nhost_name = \"nas\"\nhub_url = \"ws://hub.lan:7421\"\n");
    assert_issue(&errors, "agent.hub_url", "must use wss://");
}

#[test]
fn bind_address_must_parse() {
    let errors = hub_errors("[web]\nbind = \"localhost\"\n");
    assert_issue(&errors, "web.bind", "invalid socket address");
}

#[test]
fn urls_must_parse() {
    let errors = hub_errors("[web]\npublic_url = \"not a url\"\n");
    assert_issue(&errors, "web.public_url", "relative URL");
    let errors = hub_errors("[web]\npublic_url = \"ftp://files.lan\"\n");
    assert_issue(&errors, "web.public_url", "http or https");
}

#[test]
fn llm_base_url_must_be_http_or_https() {
    let api = "[llm.primary]\nkind = \"openai_compatible\"\nmodel = \"m\"\n";
    let errors = hub_errors(&format!("{api}base_url = \"ftp://x/v1\"\n"));
    assert_issue(&errors, "llm.primary.base_url", "http or https");
    assert!(hub(&format!("{api}base_url = \"http://localhost:8080/v1\"\n")).is_ok());
    assert!(hub(&format!("{api}base_url = \"https://api.example/v1\"\n")).is_ok());
}

#[test]
fn zero_triage_runs_per_hour_with_triage_on_is_an_error() {
    let text = "[llm.primary]\nkind = \"openai_compatible\"\nmodel = \"m\"\nbase_url = \"http://localhost:8080/v1\"\n[triage]\nenabled = true\nper_hour_runs = 0\n";
    let errors = hub_errors(text);
    assert_issue(&errors, "triage.per_hour_runs", "skip every triage run");
    let off = text.replace("enabled = true", "enabled = false");
    let (_, issues) = hub(&off).expect("valid");
    assert!(issues.iter().all(|i| i.path != "triage.per_hour_runs"));
}

#[test]
fn quiet_hours_start_must_differ_from_end() {
    let errors = hub_errors("[notify]\nquiet_hours = { start = \"08:00\", end = \"08:00\" }\n");
    assert_issue(&errors, "notify.quiet_hours", "start and end are the same");
}

#[test]
fn discord_enabled_requires_allowed_users() {
    let text = "[discord]\nbot_token = { env = \"BOT\" }\nchannel_id = 1\n";
    let errors = hub_errors(text);
    assert_issue(
        &errors,
        "discord.allowed_user_ids",
        "at least one Discord user",
    );

    let disabled = format!("{text}enabled = false\n");
    let errors = hub_errors(&disabled);
    assert!(errors.iter().all(|e| e.path != "discord.allowed_user_ids"));
}

#[test]
fn triage_enabled_requires_llm_provider() {
    let errors = hub_errors("[triage]\nenabled = true\n");
    assert_issue(&errors, "llm.primary", "no LLM provider");
    assert!(hub("[triage]\nenabled = false\n").is_ok());
}

#[test]
fn cli_kind_requires_cli_block() {
    let errors = hub_errors("[llm.primary]\nkind = \"cli\"\n");
    assert_issue(&errors, "llm.primary.cli", "needs a cli block");
    let errors = hub_errors("[llm.secondary]\nkind = \"cli\"\ncli = { args = [\"-p\"] }\n");
    assert_issue(&errors, "llm.secondary.cli", "set preset");
    assert!(hub("[llm.primary]\nkind = \"cli\"\ncli = { preset = \"codex\" }\n").is_ok());
}

#[test]
fn api_providers_require_model_and_endpoint() {
    let errors = hub_errors("[llm.primary]\nkind = \"openai_compatible\"\n");
    assert_issue(&errors, "llm.primary.model", "needs a model");
    assert_issue(&errors, "llm.primary.base_url", "base_url");
    let errors = hub_errors("[llm.primary]\nkind = \"anthropic\"\nmodel = \"m\"\n");
    assert_issue(&errors, "llm.primary.api_key", "needs an api_key");
}

#[test]
fn fallback_models_require_api_provider_and_names() {
    let api = "[llm.primary]\nkind = \"anthropic\"\nmodel = \"m\"\napi_key = { env = \"K\" }\n";
    let too_many = format!("{api}fallback_models = [\"a\", \"b\", \"c\", \"d\", \"e\", \"f\"]\n");
    let errors = hub_errors(&too_many);
    assert_issue(&errors, "llm.primary.fallback_models", "at most 5");
    let empty_entry = format!("{api}fallback_models = [\"a\", \"\"]\n");
    let errors = hub_errors(&empty_entry);
    assert_issue(&errors, "llm.primary.fallback_models", "needs a name");

    let errors = hub_errors(
        "[llm.primary]\nkind = \"cli\"\ncli = { preset = \"claude\" }\nfallback_models = [\"a\"]\n",
    );
    assert_issue(
        &errors,
        "llm.primary.fallback_models",
        "anthropic or openai_compatible",
    );

    let ok = format!("{api}fallback_models = [\"a\", \"b\"]\n");
    let env = MapEnv::new().with("K", "a-key");
    assert!(hub_with(&ok, &env).is_ok());
}

#[test]
fn host_names_are_validated() {
    let errors = agent_errors("[agent]\nhost_name = \"My NAS\"\nhub_url = \"wss://h:1\"\n");
    assert_issue(&errors, "agent.host_name", "host name");
    let errors = hub_errors("[[probes]]\nhost = \"Bad_Host\"\nkind = \"tcp\"\ntarget = \"a:1\"\n");
    assert_issue(&errors, "probes[0].host", "host name");
}

#[test]
fn http_probe_requires_expect_status() {
    let errors =
        hub_errors("[[probes]]\nhost = \"nas\"\nkind = \"http\"\ntarget = \"https://nas.lan/\"\n");
    assert_issue(&errors, "probes[0].expect_status", "expected status");
    let errors = hub_errors(
        "[[probes]]\nhost = \"nas\"\nkind = \"tcp\"\ntarget = \"nas.lan\"\nexpect_status = 200\n",
    );
    assert_issue(&errors, "probes[0].target", "host:port");
    assert_issue(&errors, "probes[0].expect_status", "only http probes");
}

#[test]
fn zero_concurrency_is_rejected() {
    let errors = hub_errors("[triage]\nconcurrency = 0\n[backup]\nkeep = 0\n");
    assert_issue(&errors, "triage.concurrency", "at least 1");
    assert_issue(&errors, "backup.keep", "at least 1");
}

#[test]
fn reserved_runs_must_leave_room_in_the_hour() {
    let errors = hub_errors("[triage]\nper_hour_runs = 2\nreserved_for_incidents = 2\n");
    assert_issue(
        &errors,
        "triage.reserved_for_incidents",
        "less than `per_hour_runs`",
    );
    let errors = hub_errors("[triage]\nper_hour_runs = 1\nreserved_for_incidents = 0\n");
    assert!(
        errors
            .iter()
            .all(|e| e.path != "triage.reserved_for_incidents"),
        "one run left after reserving none is a valid hour"
    );
}

#[test]
fn a_short_hour_loads_with_the_runs_it_can_keep() {
    let (one, issues) = hub("[triage]\nper_hour_runs = 1\n").expect("an hour of one run loads");
    assert!(
        issues
            .iter()
            .all(|i| i.path != "triage.reserved_for_incidents"),
        "the derived reservation never fails validation: {issues:#?}"
    );
    assert_eq!(
        one.triage.runs_reserved_for_incidents(),
        0,
        "an hour of one run keeps none free"
    );

    let (two, _) = hub("[triage]\nper_hour_runs = 2\n").expect("an hour of two runs still loads");
    assert_eq!(
        two.triage.runs_reserved_for_incidents(),
        1,
        "an hour of two runs keeps one free"
    );

    let (none, _) = hub("[triage]\nper_hour_runs = 0\n").expect("a zero hour stays valid");
    assert_eq!(none.triage.runs_reserved_for_incidents(), 0);

    let (default, _) = hub("").expect("the default config loads");
    assert_eq!(
        default.triage.runs_reserved_for_incidents(),
        2,
        "the default hour keeps two runs"
    );
}

#[test]
fn webhook_names_are_validated() {
    let errors = hub_errors(
        "[webhooks.\"My Hook\"]\nkind = \"generic\"\nauth = \"hmac\"\nsecret = { env = \"S\" }\n",
    );
    assert_issue(&errors, "webhooks.My Hook", "webhook names");
}

#[test]
fn docker_endpoint_must_be_unix_or_tcp() {
    let errors = agent_errors(&format!(
        "{AGENT}[docker]\nendpoint = \"http://docker:2375\"\n"
    ));
    assert_issue(&errors, "docker.endpoint", "unix://");
    assert!(
        agent(&format!(
            "{AGENT}[docker]\nendpoint = \"tcp://proxy:2375\"\n"
        ))
        .is_ok()
    );
}

#[test]
fn every_problem_is_reported_at_once() {
    let errors = hub_errors(
        "[triage]\nenabled = true\nconcurrency = 0\n[notify]\nquiet_hours = { start = \"01:00\", end = \"01:00\" }\n",
    );
    assert_eq!(errors.len(), 3, "{errors:#?}");
}

#[test]
fn agent_server_settings_are_validated() {
    let errors = hub_errors(
        "[agent_server]
public_url = \"https://hub.lan:7421\"
self_check = \"1.1.1.1\"
",
    );
    assert_issue(&errors, "agent_server.public_url", "wss://");
    assert_issue(&errors, "agent_server.self_check", "host:port");
    let errors = hub_errors(
        "[agent_server]
heartbeat = \"0s\"
",
    );
    assert_issue(&errors, "agent_server.heartbeat", "positive duration");
    let (config, _) = hub("[agent_server]
public_url = \"wss://hub.lan:7421\"
")
    .unwrap();
    assert_eq!(config.agent_server.self_check, "1.1.1.1:53");
    assert_eq!(config.agent_server.heartbeat.to_string(), "10s");
}

#[test]
fn webhook_default_host_must_parse() {
    let errors = hub_errors(
        "[webhooks.alerts]\nkind = \"generic\"\nauth = \"hmac\"\nsecret = { env = \"S\" }\ndefault_host = \"Bad_Host\"\n",
    );
    assert_issue(&errors, "webhooks.alerts.default_host", "host name");
}

#[test]
fn require_timestamp_needs_hmac() {
    let hook = |auth: &str| {
        format!(
            "[webhooks.alerts]\nkind = \"generic\"\nauth = \"{auth}\"\nsecret = {{ env = \"S\" }}\nrequire_timestamp = true\n"
        )
    };
    let errors = hub_errors(&hook("bearer"));
    assert_issue(&errors, "webhooks.alerts.require_timestamp", "hmac");
    let errors = hub_errors(&hook("hmac"));
    assert!(
        errors
            .iter()
            .all(|e| e.path != "webhooks.alerts.require_timestamp")
    );
}

#[test]
fn webhook_host_label_parses() {
    let text =
        "[webhooks.alerts]\nkind = \"alertmanager\"\nauth = \"hmac\"\nsecret = { env = \"S\" }\n";
    let errors = hub_errors(&format!("{text}host_label = \"\"\n"));
    assert_issue(&errors, "webhooks.alerts.host_label", "label name");
    let errors = hub_errors(&format!("{text}host_label = \"node\"\n"));
    assert!(
        errors
            .iter()
            .all(|e| e.path != "webhooks.alerts.host_label")
    );
}

#[test]
fn local_webhooks_non_loopback_needs_flag() {
    let open = format!("{AGENT}[local_webhooks]\nbind = \"0.0.0.0:7422\"\n");
    let errors = agent_errors(&open);
    assert_issue(&errors, "local_webhooks.bind", "loopback");
    let allowed = format!("{open}allow_non_loopback = true\n");
    assert!(agent(&allowed).is_ok());
    assert!(agent(&format!("{AGENT}[local_webhooks]\nbind = \"[::1]:7422\"\n")).is_ok());
}

#[test]
fn call_deadline_parses_defaults_and_rejects_below_ten_seconds() {
    let (config, issues) = hub("").expect("the default config loads");
    assert!(issues.is_empty());
    assert!(
        config.llm.primary.is_none(),
        "no provider, so no deadline is set"
    );

    let ok =
        "[llm.primary]\nkind = \"cli\"\ncli = { preset = \"codex\" }\ncall_deadline = \"5m\"\n";
    let (config, issues) = hub(ok).expect("a five minute deadline loads");
    assert!(issues.is_empty());
    assert_eq!(
        config
            .llm
            .primary
            .and_then(|provider| provider.call_deadline)
            .map(domovoi_config::Duration::as_signed),
        Some(jiff::SignedDuration::from_mins(5)),
    );

    let errors = hub_errors(
        "[llm.primary]\nkind = \"cli\"\ncli = { preset = \"codex\" }\ncall_deadline = \"5s\"\n",
    );
    assert_issue(&errors, "llm.primary.call_deadline", "at least 10s");
}

#[test]
fn prompt_bytes_defaults_to_128_kib_and_rejects_below_32_kib() {
    let (config, _) = hub("").expect("the default config loads");
    assert_eq!(config.triage.per_run.prompt_bytes, 131_072);

    let (config, _) = hub("[triage.per_run]\nprompt_bytes = 32768\n").expect("the minimum loads");
    assert_eq!(config.triage.per_run.prompt_bytes, 32_768);

    let errors = hub_errors("[triage.per_run]\nprompt_bytes = 1024\n");
    assert_issue(&errors, "triage.per_run.prompt_bytes", "at least 32768");
}

#[test]
fn triage_run_deadline_defaults_to_ten_minutes_for_local_models() {
    let (config, _) = hub("").expect("the default config loads");
    assert_eq!(config.triage.per_run.seconds, 600);

    let (config, _) = hub("[triage.per_run]\nseconds = 90\n").expect("an explicit value loads");
    assert_eq!(config.triage.per_run.seconds, 90);
}

#[test]
fn orchestration_rejects_zero_limits() {
    let errors = hub_errors("[orchestration]\nmax_running = 0\nloop_guard_per_hour = 0\n");
    assert_issue(&errors, "orchestration.max_running", "at least 1");
    assert_issue(&errors, "orchestration.loop_guard_per_hour", "at least 1");
    let errors = hub_errors("[orchestration.budgets]\nexecutions = 0\ncost_micros = 0\n");
    assert_issue(&errors, "orchestration.budgets.executions", "at least 1");
    assert_issue(&errors, "orchestration.budgets.cost_micros", "at least 1");
    let errors = hub_errors("[orchestration]\napproval_ttl = \"8d\"\n");
    assert_issue(&errors, "orchestration.approval_ttl", "at most 7d");
    let errors = hub_errors("[orchestration]\nquestion_timeout = \"0s\"\n");
    assert!(
        errors
            .iter()
            .any(|e| e.path == "orchestration.question_timeout")
    );
}

#[test]
fn every_error_of_a_file_is_reported_in_one_run() {
    let text = "[hub]
name = \"box\"
nmae = \"typo\"
        [web]
bind = \"nope\"
        [retention]
signals_days = 0
        [notify.digest]
time = \"25:61\"
        [llm.primary]
kind = \"openai_compatible\"
model = \"m\"
base_url = \"http://localhost:8080/v1\"
        [triage]
enabled = true
per_hour_runs = 0
";
    let errors = hub_errors(text);
    assert_issue(&errors, "hub.nmae", "unknown key");
    assert_issue(&errors, "web.bind", "invalid socket address");
    assert_issue(&errors, "notify.digest.time", "");
    assert_issue(&errors, "retention.signals_days", "must be 1 to 3650 days");
    assert_issue(
        &errors,
        "triage.per_hour_runs",
        "would skip every triage run",
    );
    assert_eq!(errors.len(), 5, "{errors:?}");
}

const TELEGRAM: &str = "[telegram]\nbot_token = { env = \"BOT\" }\nchat_id = \"-1001234567890\"\n";

#[test]
fn telegram_is_off_by_default_and_needs_nothing_while_off() {
    let env = MapEnv::new().with("BOT", "123:abc");
    let (config, issues) = hub_with(TELEGRAM, &env).expect("valid");
    let telegram = config.telegram.unwrap();
    assert!(!telegram.enabled, "default is off");
    assert!(telegram.allowed_user_ids.is_empty());
    assert!(issues.iter().all(|i| !i.path.starts_with("telegram")));
}

#[test]
fn telegram_enabled_requires_allowed_users() {
    let env = MapEnv::new().with("BOT", "123:abc");
    let errors = hub_with(&format!("{TELEGRAM}enabled = true\n"), &env).unwrap_err();
    assert_issue(
        &errors,
        "telegram.allowed_user_ids",
        "at least one Telegram user",
    );
    let (config, _) = hub_with(
        &format!("{TELEGRAM}enabled = true\nallowed_user_ids = [42, \"43\"]\n"),
        &env,
    )
    .expect("valid");
    assert_eq!(config.telegram.unwrap().allowed_user_ids, [42, 43]);
}

#[test]
fn telegram_chat_id_is_a_nonzero_number_written_as_text_or_a_number() {
    let env = MapEnv::new().with("BOT", "123:abc");
    let enabled = "enabled = true\nallowed_user_ids = [1]\n";
    for (written, expected) in [
        ("\"-1001234567890\"", Some(-1_001_234_567_890)),
        ("-1001234567890", Some(-1_001_234_567_890)),
        ("\"777\"", Some(777)),
    ] {
        let text =
            format!("[telegram]\nbot_token = {{ env = \"BOT\" }}\nchat_id = {written}\n{enabled}");
        let (config, _) = hub_with(&text, &env).expect("valid");
        assert_eq!(config.telegram.unwrap().chat_id_number(), expected);
    }
    for bad in ["\"\"", "\"0\"", "\"@mychannel\"", "\"12x\""] {
        let text =
            format!("[telegram]\nbot_token = {{ env = \"BOT\" }}\nchat_id = {bad}\n{enabled}");
        let errors = hub_with(&text, &env).unwrap_err();
        assert_issue(&errors, "telegram.chat_id", "numeric id");
    }
}

#[test]
fn telegram_needs_its_token_and_chat() {
    let env = MapEnv::new();
    assert!(hub_with("[telegram]\nchat_id = \"1\"\n", &env).is_err());
    assert!(hub_with("[telegram]\nbot_token = { env = \"BOT\" }\n", &env).is_err());
}
