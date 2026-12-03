//! Where the one-time setup link goes.
//!
//! In a container or under a service manager standard output is the log, so a link printed
//! there stays in `docker logs` or the journal for good. The link is a credential until the
//! first account exists, so it goes to a file only its owner can read, and only a terminal
//! someone is sitting at gets it printed.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

use super::HubRuntime;

/// The file in the data directory that holds the setup link while no account exists.
pub const SETUP_LINK_FILE: &str = "setup-link.txt";

/// What became of the setup link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupLinkOutcome {
    /// Standard output is a terminal a person is at: the caller prints the link there.
    Terminal,
    /// The link was written to this file, readable by its owner only; the caller names the
    /// path and never the link.
    File(PathBuf),
}

/// Whether standard output is a terminal nobody else reads afterwards: it is a terminal, and
/// this is not a container, where a terminal attached with `docker run -t` is still logged.
#[must_use]
pub fn stdout_is_private_terminal() -> bool {
    std::io::stdout().is_terminal() && !Path::new("/.dockerenv").exists()
}

/// Gives the setup link to the person starting the hub: on a private terminal it is for the
/// caller to print, anywhere else it is written to [`SETUP_LINK_FILE`] in `data_dir` with
/// mode 0600, replacing an older file so the mode is never looser than that.
///
/// # Errors
/// The file could not be written.
pub fn publish(
    link: &str,
    data_dir: &Path,
    on_private_terminal: bool,
) -> std::io::Result<SetupLinkOutcome> {
    // A file of an earlier start holds a token that is no longer the one in force.
    clear(data_dir);
    if on_private_terminal {
        return Ok(SetupLinkOutcome::Terminal);
    }
    let path = data_dir.join(SETUP_LINK_FILE);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&path)?;
    writeln!(file, "{link}")?;
    file.sync_all()?;
    Ok(SetupLinkOutcome::File(path))
}

/// Removes the file of an earlier start once no setup is pending: its token is spent.
pub fn clear(data_dir: &Path) {
    let path = data_dir.join(SETUP_LINK_FILE);
    match std::fs::remove_file(&path) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            tracing::warn!(path = %path.display(), %err, "could not remove the old setup link file");
        }
    }
}

/// A line telling the owner to swap the link's address for the one they reach the hub on,
/// when `[web] public_url` is unset and the link therefore carries the listener's address:
/// in a container that address is the container's own, not the published port.
#[must_use]
pub fn address_hint(link: &str, public_url_set: bool) -> Option<String> {
    if public_url_set {
        return None;
    }
    let url = url::Url::parse(link).ok()?;
    let host = url.host_str()?;
    let authority = url
        .port()
        .map_or_else(|| host.to_owned(), |p| format!("{host}:{p}"));
    Some(format!(
        "The link uses {authority} because [web] public_url is not set: replace {authority} with the address you reach the hub on (for a Docker port published elsewhere, the host and that port), or set public_url."
    ))
}

impl HubRuntime {
    /// Whether `[web] public_url` is set, so the setup link already carries the address
    /// people reach the hub on.
    #[must_use]
    pub fn public_url_is_set(&self) -> bool {
        self.config.web.public_url.is_some()
    }

    /// Has the hub remove the setup link file when the admin account is created.
    pub fn remove_setup_file_when_used(&self, path: PathBuf) {
        self.auth.remove_setup_file_when_used(path);
    }

    /// The directory the hub keeps its data in, where the setup link file goes.
    #[must_use]
    pub fn data_dir(&self) -> &Path {
        &self.config.hub.data_dir
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("domovoi-setup-link-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn without_a_private_terminal_the_link_goes_to_a_file_only_its_owner_reads() {
        let data = dir();
        let link = "https://hub.example/setup?token=0123456789abcdef";
        let outcome = publish(link, &data, false).unwrap();
        let SetupLinkOutcome::File(path) = outcome else {
            panic!("expected a file, got {outcome:?}");
        };
        assert_eq!(path, data.join(SETUP_LINK_FILE));
        assert_eq!(std::fs::read_to_string(&path).unwrap().trim(), link);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn the_address_hint_names_the_address_to_replace_only_when_public_url_is_unset() {
        let link = "http://127.0.0.1:7420/setup?token=abc";
        let hint = address_hint(link, false).unwrap();
        assert!(
            hint.contains("replace 127.0.0.1:7420 with the address you reach the hub on"),
            "{hint}"
        );
        assert!(!hint.contains("token"), "{hint}");
        assert_eq!(address_hint(link, true), None);
    }

    #[test]
    fn on_a_private_terminal_nothing_is_written() {
        let data = dir();
        let outcome = publish("https://hub.example/setup?token=abc", &data, true).unwrap();
        assert_eq!(outcome, SetupLinkOutcome::Terminal);
        assert!(!data.join(SETUP_LINK_FILE).exists());
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn an_older_file_with_a_looser_mode_is_replaced_by_a_private_one() {
        use std::os::unix::fs::PermissionsExt;
        let data = dir();
        let path = data.join(SETUP_LINK_FILE);
        std::fs::write(&path, "old").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        publish("https://hub.example/setup?token=new", &data, false).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("token=new")
        );
        clear(&data);
        assert!(!path.exists());
        std::fs::remove_dir_all(&data).unwrap();
    }
}
