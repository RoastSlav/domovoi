//! The `domovoi` command line, run as a real process.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use assert_cmd::Command;
    use predicates::str::contains;

    fn domovoi() -> Command {
        let mut cmd = Command::cargo_bin("domovoi").unwrap();
        cmd.timeout(std::time::Duration::from_secs(60));
        cmd
    }

    fn workspace() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The variables the example configurations refer to.
    const EXAMPLE_ENV: [(&str, &str); 12] = [
        ("ANTHROPIC_API_KEY", "sk-ant-test"),
        ("DISCORD_BOT_TOKEN", "bot-token"),
        (
            "DISCORD_WEBHOOK_URL",
            "https://discord.com/api/webhooks/1/abc",
        ),
        ("DOMOVOI_ALERTS_TOKEN", "alerts-token"),
        ("DOMOVOI_HEARTBEAT_URL", "https://hc.example.net/ping/abc"),
        ("DOMOVOI_LOCAL_WEBHOOK_TOKEN", "local-token"),
        ("DOMOVOI_METRICS_TOKEN", "metrics-token"),
        ("DOMOVOI_MATRIX_TOKEN", "matrix-token"),
        ("DOMOVOI_NTFY_TOKEN", "ntfy-token"),
        ("DOMOVOI_NTFY_URL", "https://ntfy.example.net/domovoi"),
        ("OLLAMA_API_KEY", "ollama-key"),
        ("TELEGRAM_BOT_TOKEN", "123456:telegram-token"),
    ];

    #[test]
    fn version_prints_target_and_commit() {
        domovoi()
            .arg("version")
            .assert()
            .success()
            .stdout(contains(env!("CARGO_PKG_VERSION")))
            .stdout(contains("commit:"))
            .stdout(contains("built:"))
            .stdout(contains("target:"))
            .stdout(contains(std::env::consts::ARCH));
    }

    #[test]
    fn help_lists_every_command() {
        let assert = domovoi().arg("--help").assert().success();
        let out = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
        for command in [
            "hub", "agent", "check", "notify", "selftest", "digest", "version",
        ] {
            assert!(out.contains(command), "{command} missing from:\n{out}");
        }
    }

    #[test]
    fn check_config_accepts_examples_and_reports_paths_for_errors() {
        for (file, kind) in [
            ("hub.toml", "hub"),
            ("hub.full.toml", "hub"),
            ("agent.toml", "agent"),
        ] {
            domovoi()
                .args(["check", "config", "--kind", kind])
                .arg(workspace().join("examples").join(file))
                .envs(EXAMPLE_ENV)
                .assert()
                .success()
                .stdout(contains("ok"));
        }
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("hub.toml");
        fs::write(&bad, "[hub]\nname = \"box\"\nnmae = \"typo\"\n").unwrap();
        domovoi()
            .args(["check", "config"])
            .arg(&bad)
            .assert()
            .failure()
            .stdout(contains("error: hub.nmae"))
            .stdout(contains("1 error(s)"));
        let secret = dir.path().join("secret.toml");
        fs::write(
            &secret,
            "[hub]\nname = \"box\"\n[llm.primary]\nkind = \"anthropic\"\nmodel = \"m\"\napi_key = { env = \"DOMOVOI_TEST_UNSET_KEY\" }\n",
        )
        .unwrap();
        domovoi()
            .args(["check", "config", "--kind", "hub"])
            .arg(&secret)
            .env_remove("DOMOVOI_TEST_UNSET_KEY")
            .assert()
            .failure()
            .stdout(contains("llm.primary.api_key"));
    }

    #[test]
    fn check_config_lists_every_error_and_counts_them() {
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("hub.toml");
        fs::write(
            &bad,
            "[hub]
name = \"box\"
[web]
bind = \"nope\"
[retention]
signals_days = 0
[notify.digest]
time = \"25:61\"
",
        )
        .unwrap();
        domovoi()
            .args(["check", "config"])
            .arg(&bad)
            .assert()
            .failure()
            .stdout(contains("error: web.bind"))
            .stdout(contains("error: retention.signals_days"))
            .stdout(contains("error: notify.digest.time"))
            .stdout(contains("3 error(s)"));
    }

    #[test]
    fn check_config_still_reports_web_bind_when_the_environment_overrides_it() {
        // The container image sets DOMOVOI_WEB__BIND; the file's bad value must not vanish.
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("hub.toml");
        fs::write(
            &bad,
            "[hub]
name = \"box\"
[web]
bind = \"nope\"
[retention]
signals_days = 0
",
        )
        .unwrap();
        domovoi()
            .args(["check", "config"])
            .arg(&bad)
            .env("DOMOVOI_WEB__BIND", "0.0.0.0:7420")
            .assert()
            .failure()
            .stdout(contains("error: web.bind"))
            .stdout(contains("error: retention.signals_days"))
            .stdout(contains("2 error(s)"));
    }

    #[test]
    fn check_config_judges_helper_toml_with_the_helpers_parser() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("helper.toml");
        fs::write(&path, "groups = [\"docker.read\", \"systemd.restart\"]\n").unwrap();
        // The kind is guessed from the name, and can be said.
        for args in [
            &["check", "config"][..],
            &["check", "config", "--kind", "helper"],
        ] {
            domovoi()
                .args(args)
                .arg(&path)
                .assert()
                .failure()
                .stdout(contains(
                    "unknown helper group `systemd.restart`; known groups are",
                ))
                .stdout(contains("1 error(s)"));
        }
        fs::write(
            &path,
            "groups = [\"docker.read\"]\n[safety]\nmanagment_cidrs = []\n",
        )
        .unwrap();
        domovoi()
            .args(["check", "config"])
            .arg(&path)
            .assert()
            .failure()
            .stdout(contains("safety.managment_cidrs"));
        fs::write(&path, "groups = [\"docker.read\"]\n").unwrap();
        domovoi()
            .args(["check", "config"])
            .arg(&path)
            .assert()
            .success()
            .stdout(contains("ok (0 warning(s))"));
    }

    #[test]
    fn a_config_without_required_keys_names_all_of_them_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("agent.toml");
        fs::write(&config, "[agent]\n").unwrap();
        domovoi()
            .args(["check", "config", "--kind", "agent"])
            .arg(&config)
            .assert()
            .failure()
            .stdout(contains(
                "agent.host_name: missing required key `host_name`",
            ))
            .stdout(contains("agent.hub_url: missing required key `hub_url`"));
    }

    /// The hub address and the name come from the command line, so the file need not hold
    /// them. The run stops later, at the hub that is not there, and leaves the file alone.
    #[test]
    fn enroll_does_not_ask_the_file_for_what_the_command_line_says() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("agent.toml");
        let text = format!(
            "[agent]\nstate_dir = '{}'\n[docker]\nenabled = false\n",
            dir.path().join("state").display()
        );
        fs::write(&config, &text).unwrap();
        let enroll = |name: &[&str]| {
            let assert = domovoi()
                .args([
                    "agent",
                    "enroll",
                    "--hub",
                    "wss://127.0.0.1:9",
                    "--token",
                    "t",
                ])
                .args(["--fingerprint", "not-a-fingerprint"])
                .args(name)
                .arg("--config")
                .arg(&config)
                .assert()
                .failure();
            String::from_utf8_lossy(&assert.get_output().stderr).into_owned()
        };
        let named = enroll(&["--name", "box"]);
        assert!(
            named.contains("--fingerprint"),
            "the config loaded: {named}"
        );
        let unnamed = enroll(&[]);
        assert!(
            unnamed.contains("missing required key `host_name`"),
            "{unnamed}"
        );
        assert!(!unnamed.contains("hub_url"), "{unnamed}");
        assert!(unnamed.contains("--name"), "{unnamed}");
        assert_eq!(fs::read_to_string(&config).unwrap(), text);
    }

    #[test]
    fn check_skills_without_a_folder_uses_the_agents_skills_dir() {
        let dir = tempfile::tempdir().unwrap();
        let skills = dir.path().join("my-skills");
        fs::create_dir(&skills).unwrap();
        let config = dir.path().join("agent.toml");
        fs::write(
            &config,
            format!(
                "[agent]\nhost_name = \"box\"\nhub_url = \"wss://hub.example:7421\"\nskills_dir = '{}'\n",
                skills.display()
            ),
        )
        .unwrap();
        domovoi()
            .args(["check", "skills"])
            .env("DOMOVOI_AGENT_CONFIG", &config)
            .assert()
            .success()
            .stdout(contains(format!("{}: 0 valid", skills.display())));
        domovoi()
            .args(["check", "skills"])
            .env("DOMOVOI_AGENT_CONFIG", dir.path().join("none.toml"))
            .assert()
            .stdout(contains("/etc/domovoi/skills: "));
    }

    /// Root reads everything, so there is nothing to refuse.
    #[cfg(unix)]
    #[test]
    fn a_refused_file_is_answered_with_a_sudo_hint() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let skills = dir.path().join("skills");
        fs::create_dir(&skills).unwrap();
        let config = dir.path().join("agent.toml");
        fs::write(&config, "[agent]\n").unwrap();
        for path in [&skills, &config] {
            fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
        }
        if fs::read_to_string(&config).is_ok() {
            return;
        }
        for command in [
            &["check", "run", "--config"][..],
            &["agent", "status", "--config"],
        ] {
            domovoi()
                .args(command)
                .arg(&config)
                .assert()
                .failure()
                .stderr(contains("Permission denied"))
                .stderr(contains("sudo -u domovoi-agent"));
        }
        for command in [&["check", "skills"][..], &["check", "config"]] {
            let path = if command[1] == "skills" {
                &skills
            } else {
                &config
            };
            domovoi()
                .args(command)
                .arg(path)
                .assert()
                .failure()
                .stderr(contains("sudo"));
        }
        fs::set_permissions(&skills, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn check_skills_lists_valid_and_invalid() {
        use std::os::unix::fs::PermissionsExt;

        let fixtures = workspace().join("crates/domovoi-runner/tests/fixtures/skills");
        let dir = tempfile::tempdir().unwrap();
        for skill in ["echo_args", "broken"] {
            let to = dir.path().join(skill);
            fs::create_dir(&to).unwrap();
            for file in ["skill.toml", "run"] {
                fs::copy(fixtures.join(skill).join(file), to.join(file)).unwrap();
            }
            fs::set_permissions(to.join("run"), fs::Permissions::from_mode(0o755)).unwrap();
        }
        domovoi()
            .args(["check", "skills"])
            .arg(dir.path())
            .assert()
            .failure()
            .stdout(contains("ok     echo_args (read)"))
            .stdout(contains("error"))
            .stdout(contains("broken"))
            .stdout(contains("1 valid, 1 with issues"));
    }

    /// The starter skills in `examples/skills` all load. They are copied first so the
    /// checkout's umask cannot leave a folder group-writable.
    #[cfg(unix)]
    #[test]
    fn starter_skills_validate() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let skills = dir.path().join("skills");
        copy_tree(&workspace().join("examples/skills"), &skills);
        for entry in fs::read_dir(&skills).unwrap() {
            let folder = entry.unwrap().path();
            fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
            fs::set_permissions(folder.join("run"), fs::Permissions::from_mode(0o755)).unwrap();
        }
        domovoi()
            .args(["check", "skills"])
            .arg(&skills)
            .assert()
            .success()
            .stdout(contains("ok     power_status (read)"))
            .stdout(contains("ok     hardware_health (read)"))
            .stdout(contains("ok     log_summary (read)"))
            .stdout(contains("ok     service_list (read)"))
            .stdout(contains("ok     vacuum_journal (destructive)"))
            .stdout(contains("11 valid, 0 with issues"));
    }

    /// The `hardware_health` starter skill must never wake sleeping disks, so every
    /// `smartctl` it runs carries the `-n standby` guard like the built-in check.
    #[test]
    fn hardware_health_never_wakes_sleeping_disks() {
        let run = workspace()
            .join("examples")
            .join("skills")
            .join("hardware_health")
            .join("run");
        let text = fs::read_to_string(&run).unwrap();
        let invocations: Vec<&str> = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("#") && line.contains("smartctl -"))
            .collect();
        assert!(!invocations.is_empty(), "the script runs no smartctl");
        assert!(
            invocations.iter().all(|line| line.contains("-n standby")),
            "a smartctl call lacks the -n standby guard",
        );
    }

    fn copy_tree(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_tree(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).unwrap();
            }
        }
    }

    #[test]
    fn check_run_executes_checks_against_a_fixture_root() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        copy_tree(
            &workspace().join("crates/domovoi-checks/tests/fixtures/system/healthy"),
            &root,
        );
        let config = dir.path().join("agent.toml");
        fs::write(
            &config,
            format!(
                "[agent]\nhost_name = \"box\"\nhub_url = \"wss://hub.example:7421\"\nstate_dir = '{}'\nskills_dir = '{}'\nhost_root = '{}'\n[docker]\nenabled = false\n",
                dir.path().join("state").display(),
                dir.path().join("skills").display(),
                root.display()
            ),
        )
        .unwrap();
        let assert = domovoi()
            .args(["check", "run", "--json", "--config"])
            .arg(&config)
            .assert()
            .success();
        let runs: serde_json::Value = serde_json::from_slice(&assert.get_output().stdout).unwrap();
        let runs = runs.as_array().unwrap();
        let memory = runs
            .iter()
            .find(|r| r["check"] == "memory.available")
            .expect("memory.available ran");
        assert!(memory["error"].is_null(), "{memory}");
        assert_eq!(memory["observations"][0]["firing"], false, "{memory}");
        assert!(
            !dir.path().join("state").join("checks.json").exists(),
            "a dry run leaves no check state behind"
        );

        domovoi()
            .args(["check", "run", "--only", "memory.available", "--config"])
            .arg(&config)
            .assert()
            .success()
            .stdout(contains("memory.available:"))
            .stdout(contains("1 checks"));
        domovoi()
            .args(["check", "run", "--only", "no.such", "--config"])
            .arg(&config)
            .assert()
            .failure()
            .stderr(contains("no enabled check named no.such"));
    }

    #[test]
    fn agent_status_reports_incompatible_state() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let config = dir.path().join("agent.toml");
        fs::write(
            &config,
            format!(
                "[agent]\nhost_name = \"box\"\nhub_url = \"wss://hub.example:7421\"\nstate_dir = '{}'\nskills_dir = '{}'\n[docker]\nenabled = false\n",
                state.display(),
                dir.path().join("skills").display()
            ),
        )
        .unwrap();
        domovoi_agent::link::status::write(
            &state,
            &domovoi_agent::link::status::LinkStatus {
                state: "incompatible".to_owned(),
                updated_at: "2026-01-02T03:04:05Z".parse().unwrap(),
                connected_since: None,
                hub_protocol: Some("1.2".to_owned()),
                agent_protocol: Some("1.1".to_owned()),
                last_notice_at: None,
                detail: Some("the hub speaks protocol 1.2".to_owned()),
            },
        )
        .unwrap();
        domovoi()
            .args(["agent", "status", "--config"])
            .arg(&config)
            .assert()
            .success()
            .stdout(contains("incompatible"))
            .stdout(contains("1.1"))
            .stdout(contains("1.2"));
    }

    #[test]
    fn agent_status_too_old_reject_reports_the_detail() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let config = dir.path().join("agent.toml");
        fs::write(
            &config,
            format!(
                "[agent]\nhost_name = \"box\"\nhub_url = \"wss://hub.example:7421\"\nstate_dir = '{}'\nskills_dir = '{}'\n[docker]\nenabled = false\n",
                state.display(),
                dir.path().join("skills").display()
            ),
        )
        .unwrap();
        let detail = "this agent is release 0.0.1, older than the hub's minimum 0.0.5; \
                      update the agent; upgrade the agent and restart it; staying up without \
                      reconnecting";
        domovoi_agent::link::status::write(
            &state,
            &domovoi_agent::link::status::LinkStatus {
                state: "incompatible".to_owned(),
                updated_at: "2026-01-02T03:04:05Z".parse().unwrap(),
                connected_since: None,
                hub_protocol: None,
                agent_protocol: None,
                last_notice_at: None,
                detail: Some(detail.to_owned()),
            },
        )
        .unwrap();
        let assert = domovoi()
            .args(["agent", "status", "--config"])
            .arg(&config)
            .assert()
            .success();
        let out = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
        assert!(out.contains("older than the hub's minimum"), "{out}");
        assert!(out.contains("updated 2026-01-02T03:04:05Z"), "{out}");
        assert!(!out.contains("protocol unknown"), "{out}");
    }

    #[test]
    fn agent_status_incompatible_without_detail_names_the_upgrade() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        let config = dir.path().join("agent.toml");
        fs::write(
            &config,
            format!(
                "[agent]\nhost_name = \"box\"\nhub_url = \"wss://hub.example:7421\"\nstate_dir = '{}'\nskills_dir = '{}'\n[docker]\nenabled = false\n",
                state.display(),
                dir.path().join("skills").display()
            ),
        )
        .unwrap();
        domovoi_agent::link::status::write(
            &state,
            &domovoi_agent::link::status::LinkStatus {
                state: "incompatible".to_owned(),
                updated_at: "2026-01-02T03:04:05Z".parse().unwrap(),
                connected_since: None,
                hub_protocol: None,
                agent_protocol: None,
                last_notice_at: None,
                detail: None,
            },
        )
        .unwrap();
        let assert = domovoi()
            .args(["agent", "status", "--config"])
            .arg(&config)
            .assert()
            .success();
        let out = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
        assert!(out.contains("incompatible:"), "{out}");
        assert!(out.contains("upgrade the agent"), "{out}");
        assert!(out.contains("updated 2026-01-02T03:04:05Z"), "{out}");
        assert!(!out.contains("protocol unknown"), "{out}");
    }

    #[test]
    fn agent_status_without_file_says_not_run_yet() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("agent.toml");
        fs::write(
            &config,
            format!(
                "[agent]\nhost_name = \"box\"\nhub_url = \"wss://hub.example:7421\"\nstate_dir = '{}'\nskills_dir = '{}'\n[docker]\nenabled = false\n",
                dir.path().join("state").display(),
                dir.path().join("skills").display()
            ),
        )
        .unwrap();
        domovoi()
            .args(["agent", "status", "--config"])
            .arg(&config)
            .assert()
            .success()
            .stdout(contains("has not run yet"));
    }

    #[test]
    fn selftest_offline_passes_all_stages() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("hub.toml");
        fs::write(
            &config,
            format!(
                "[hub]\nname = \"selftest\"\ndata_dir = '{}'\n[web]\nbind = \"127.0.0.1:0\"\n[agent_server]\nbind = \"127.0.0.1:0\"\n",
                dir.path().join("data").display()
            ),
        )
        .unwrap();
        domovoi()
            .args(["selftest", "--offline", "--config"])
            .arg(&config)
            .assert()
            .success()
            .stdout(contains("PASS  config"))
            .stdout(contains("PASS  store"))
            .stdout(contains("PASS  manager"))
            .stdout(contains("PASS  triage"))
            .stdout(contains("PASS  card"))
            .stdout(contains("PASS  gateway"))
            .stdout(contains("selftest passed"));
        assert!(
            !dir.path().join("data").exists(),
            "the selftest never touches the real data directory"
        );
    }
}
