//! `domovoi hub run` as a real process: single-box mode and shutdown on SIGTERM.
//!
//! Every wait here is bounded and the hub is killed when a test ends, however it ends,
//! so a stuck hub fails the test instead of stalling the run.

#![cfg(unix)]

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::path::Path;
    use std::process::{Child, ExitStatus, Stdio};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use assert_cmd::cargo::CommandCargoExt;
    use nix::sys::signal::{Signal, kill};
    use nix::unistd::Pid;

    /// The hub process; killed on drop.
    struct Hub {
        child: Child,
        lines: mpsc::Receiver<String>,
    }

    impl Drop for Hub {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    impl Hub {
        fn start(dir: &Path, local_agent: bool) -> (Self, String) {
            let web = free_port();
            let agents = free_port();
            let config = dir.join("hub.toml");
            std::fs::write(
                &config,
                format!(
                    "[hub]\nname = \"boxhub\"\ndata_dir = '{}'\n[web]\nbind = \"127.0.0.1:{web}\"\n[agent_server]\nbind = \"127.0.0.1:{agents}\"\n",
                    dir.join("data").display()
                ),
            )
            .unwrap();
            let mut command = std::process::Command::cargo_bin("domovoi").unwrap();
            command
                .args(["hub", "run", "--config"])
                .arg(&config)
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            if local_agent {
                let root = dir.join("root");
                std::fs::create_dir_all(root.join("proc/sys/kernel/random")).unwrap();
                std::fs::write(
                    root.join("proc/sys/kernel/random/boot_id"),
                    "018f0000-0000-7000-8000-000000000001\n",
                )
                .unwrap();
                std::fs::write(root.join("proc/uptime"), "1.00 1.00\n").unwrap();
                let agent = dir.join("agent.toml");
                std::fs::write(
                    &agent,
                    format!(
                        "[agent]\nhost_name = \"boxhub\"\nhub_url = \"wss://127.0.0.1:{agents}\"\nstate_dir = '{}'\nskills_dir = '{}'\nhost_root = '{}'\n",
                        dir.join("agent-state").display(),
                        dir.join("skills").display(),
                        root.display()
                    ),
                )
                .unwrap();
                command.arg("--with-local-agent").arg(&agent);
            }
            let mut child = command.spawn().unwrap();
            let stdout = child.stdout.take().unwrap();
            let (tx, lines) = mpsc::channel();
            std::thread::spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    let _ = tx.send(line);
                }
            });
            (Self { child, lines }, format!("http://127.0.0.1:{web}"))
        }

        fn setup_token(&self) -> String {
            let deadline = Instant::now() + Duration::from_secs(30);
            while let Some(left) = deadline.checked_duration_since(Instant::now()) {
                let Ok(line) = self.lines.recv_timeout(left) else {
                    break;
                };
                assert!(
                    !line.contains("/setup?token="),
                    "the setup link must not go to a pipe, which is a log: {line}"
                );
                // The hub names the private file that holds the link.
                if let Some((_, path)) = line.split_once("written to: ") {
                    let text = std::fs::read_to_string(path.trim()).unwrap();
                    let (_, token) = text.split_once("/setup?token=").unwrap();
                    assert_eq!(
                        {
                            use std::os::unix::fs::PermissionsExt;
                            std::fs::metadata(path.trim()).unwrap().permissions().mode() & 0o777
                        },
                        0o600,
                        "the file holding the link is private"
                    );
                    // The link names the listener, not the address the owner reaches the hub on.
                    let hint = (0..3)
                        .filter_map(|_| self.lines.recv_timeout(Duration::from_secs(5)).ok())
                        .find(|line| line.contains("replace 127.0.0.1:"));
                    assert!(
                        hint.is_some_and(
                            |line| line.contains("with the address you reach the hub on")
                        ),
                        "the output must tell the owner to replace the address"
                    );
                    return token.trim().to_owned();
                }
            }
            panic!("the hub printed no setup link");
        }

        fn terminate(&mut self) -> (ExitStatus, Duration) {
            let pid = Pid::from_raw(i32::try_from(self.child.id()).unwrap());
            let sent = Instant::now();
            kill(pid, Signal::SIGTERM).unwrap();
            loop {
                if let Some(status) = self.child.try_wait().unwrap() {
                    return (status, sent.elapsed());
                }
                assert!(
                    sent.elapsed() < Duration::from_secs(20),
                    "the hub ignored SIGTERM for 20 seconds"
                );
                let _ = self.lines.recv_timeout(Duration::from_millis(50));
            }
        }
    }

    /// A free port below the kernel's ephemeral range (32768 and up on Linux), so an
    /// outgoing connection or a `bind(0)` in another test cannot take it between this
    /// check and the hub binding it.
    fn free_port() -> u16 {
        use std::sync::atomic::{AtomicU32, Ordering};
        static TRIES: AtomicU32 = AtomicU32::new(0);
        loop {
            let n = TRIES.fetch_add(1, Ordering::Relaxed);
            let offset = std::process::id()
                .wrapping_mul(7919)
                .wrapping_add(n.wrapping_mul(104_729))
                % 12_000;
            let port = 20_000 + u16::try_from(offset).unwrap();
            if TcpListener::bind(("127.0.0.1", port)).is_ok() {
                return port;
            }
        }
    }

    fn client() -> reqwest::Client {
        let _ = rustls::crypto::ring::default_provider().install_default();
        reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap()
    }

    async fn wait_healthy(client: &reqwest::Client, base: &str) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            if let Ok(reply) = client.get(format!("{base}/healthz")).send().await
                && reply.status().is_success()
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("the hub did not become healthy within 30 seconds");
    }

    /// Polls until `check` returns `Some`, for at most 20 seconds.
    async fn eventually<T, F, Fut>(what: &str, mut check: F) -> T
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Option<T>>,
    {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            if let Some(found) = check().await {
                return found;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        panic!("{what} did not happen within 20 seconds");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn single_box_hub_and_agent_connect_in_process() {
        let dir = tempfile::tempdir().unwrap();
        let (mut hub, base) = Hub::start(dir.path(), true);
        let token = hub.setup_token();
        let client = client();
        wait_healthy(&client, &base).await;

        let reply = client
            .post(format!("{base}/api/v1/auth/setup"))
            .json(&serde_json::json!({
                "token": token,
                "username": "admin",
                "password": "correct horse battery"
            }))
            .send()
            .await
            .unwrap();
        assert!(reply.status().is_success(), "setup: {}", reply.status());
        assert!(
            !dir.path().join("data").join("setup-link.txt").exists(),
            "the setup link file must be gone the moment the account exists"
        );
        let cookie = reply
            .headers()
            .get(reqwest::header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();

        let host = eventually("the local agent connecting", || {
            let client = client.clone();
            let cookie = cookie.clone();
            let base = base.clone();
            async move {
                let hosts: serde_json::Value = client
                    .get(format!("{base}/api/v1/hosts"))
                    .header(reqwest::header::COOKIE, cookie)
                    .send()
                    .await
                    .ok()?
                    .json()
                    .await
                    .ok()?;
                hosts
                    .as_array()?
                    .iter()
                    .find(|h| h["kind"] == "local" && h["connected"] == true)
                    .cloned()
            }
        })
        .await;
        assert_eq!(host["name"], "boxhub");
        assert_eq!(host["version"], env!("CARGO_PKG_VERSION"));

        let metrics = client
            .get(format!("{base}/metrics"))
            .header(reqwest::header::COOKIE, cookie)
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        assert!(metrics.contains("domovoi_agents_connected 1"), "{metrics}");
        assert!(
            dir.path().join("agent-state/identity.json").exists(),
            "the local agent saved its key"
        );

        let (status, took) = hub.terminate();
        assert!(status.success(), "{status}");
        assert!(took < Duration::from_secs(15), "{took:?}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn sigterm_shuts_down_cleanly_within_15_seconds() {
        let dir = tempfile::tempdir().unwrap();
        let (mut hub, base) = Hub::start(dir.path(), false);
        wait_healthy(&client(), &base).await;
        let (status, took) = hub.terminate();
        assert!(status.success(), "{status}");
        assert!(took < Duration::from_secs(15), "{took:?}");
        // The data directory is free again: an admin command can open it.
        let mut list = assert_cmd::Command::cargo_bin("domovoi").unwrap();
        list.args(["hub", "agent", "list", "--config"])
            .arg(dir.path().join("hub.toml"))
            .timeout(Duration::from_secs(30))
            .assert()
            .success();
    }
}
