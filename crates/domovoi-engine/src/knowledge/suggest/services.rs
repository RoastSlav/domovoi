//! The running systemd services of a host, read from the `services` tool's `Key=Value`
//! blocks. Pure.

/// Most services one host contributes to a review.
pub const MAX_SERVICES: usize = 120;

/// Most units kept in each of a service's dependency lists.
const MAX_LISTED: usize = 20;

/// One running service as systemd records it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Service {
    /// The unit name, such as `media.service`.
    pub name: String,
    /// Its description.
    pub description: Option<String>,
    /// The account it runs as; `None` for root.
    pub user: Option<String>,
    /// Units it needs started and stops without (`Requires=`, `BindsTo=`).
    pub requires: Vec<String>,
    /// Units it would like started (`Wants=`).
    pub wants: Vec<String>,
    /// Units it starts after (`After=`), an order rather than a need.
    pub after: Vec<String>,
    /// Folders it works in: its working directory, its state directories under `/var/lib`
    /// and the paths it may write.
    pub folders: Vec<String>,
    /// The program it runs.
    pub program: Option<String>,
}

/// The services in `text`, one block per unit separated by blank lines, at most
/// [`MAX_SERVICES`]. Blocks without an `Id` are skipped.
#[must_use]
pub fn parse_services(text: &str) -> Vec<Service> {
    let mut out = Vec::new();
    let mut current = Service::default();
    for line in text.lines().chain(std::iter::once("")) {
        let line = line.trim();
        if line.is_empty() {
            if !current.name.is_empty() && out.len() < MAX_SERVICES {
                current.folders.sort();
                current.folders.dedup();
                out.push(std::mem::take(&mut current));
            }
            current = Service::default();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        let units = || -> Vec<String> {
            value
                .split_whitespace()
                .filter(|u| {
                    u.ends_with(".service") || u.ends_with(".mount") || u.ends_with(".socket")
                })
                .take(MAX_LISTED)
                .map(str::to_owned)
                .collect()
        };
        match key {
            "Id" => current.name = value.to_owned(),
            "Description" => current.description = Some(value.to_owned()),
            "User" if value != "root" => current.user = Some(value.to_owned()),
            "Requires" | "BindsTo" => current.requires.extend(units()),
            "Wants" => current.wants = units(),
            "After" => current.after = units(),
            "WorkingDirectory" => {
                let dir = value.trim_start_matches(['-', '!']);
                if dir.starts_with('/') && dir != "/" {
                    current.folders.push(dir.to_owned());
                }
            }
            "StateDirectory" => current.folders.extend(
                value
                    .split_whitespace()
                    .filter(|d| !d.contains(".."))
                    .map(|d| format!("/var/lib/{}", d.split(':').next().unwrap_or(d))),
            ),
            "ReadWritePaths" => current.folders.extend(
                value
                    .split_whitespace()
                    .map(|p| p.trim_start_matches(['-', '+']))
                    .filter(|p| p.starts_with('/') && *p != "/")
                    .take(MAX_LISTED)
                    .map(str::to_owned),
            ),
            "ExecStart" => current.program = Some(value.to_owned()),
            _ => {}
        }
    }
    out
}

/// `service` as the rest of its prompt line.
#[must_use]
pub fn described(service: &Service) -> String {
    let mut parts = Vec::new();
    if let Some(d) = &service.description {
        parts.push(format!("says \"{d}\""));
    }
    if let Some(p) = &service.program {
        parts.push(format!("runs {p}"));
    }
    parts.push(format!("as {}", service.user.as_deref().unwrap_or("root")));
    for (what, list) in [
        ("requires", &service.requires),
        ("wants", &service.wants),
        ("after", &service.after),
    ] {
        if !list.is_empty() {
            parts.push(format!("{what} {}", list.join(" ")));
        }
    }
    if !service.folders.is_empty() {
        parts.push(format!("works in {}", service.folders.join(" ")));
    }
    parts.join("; ")
}

/// Whether `path` is one of `folders` or inside one.
#[must_use]
pub fn within(folders: &[String], path: &str) -> bool {
    folders
        .iter()
        .any(|f| path == f || path.starts_with(&format!("{}/", f.trim_end_matches('/'))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_a_service_needs_and_where_it_works() {
        let text = "Id=media.service\nDescription=Media server\nUser=media\n\
Requires=network-online.target store.mount\nBindsTo=db.service\nWants=index.service\n\
After=network.target db.service\nWorkingDirectory=-/srv/media\nStateDirectory=media media/cache\n\
ReadWritePaths=/mnt/library -/var/log/media\nExecStart=/usr/lib/media/server\n\n\
Id=cron.service\nUser=root\n";
        let got = parse_services(text);
        assert_eq!(got.len(), 2);
        assert_eq!(
            got[0],
            Service {
                name: "media.service".to_owned(),
                description: Some("Media server".to_owned()),
                user: Some("media".to_owned()),
                requires: vec!["store.mount".to_owned(), "db.service".to_owned()],
                wants: vec!["index.service".to_owned()],
                after: vec!["db.service".to_owned()],
                folders: [
                    "/mnt/library",
                    "/srv/media",
                    "/var/lib/media",
                    "/var/lib/media/cache",
                    "/var/log/media",
                ]
                .map(str::to_owned)
                .to_vec(),
                program: Some("/usr/lib/media/server".to_owned()),
            }
        );
        assert_eq!(got[1].user, None);
        assert!(within(&got[0].folders, "/mnt/library/movies"));
        assert!(!within(&got[0].folders, "/mnt/library2"));
    }
}
