//! What `docker inspect` says about one container that bears on how it fits in. Pure.
//!
//! Only what Docker itself records is read: compose labels, the network mode, links,
//! networks, exposed ports, the image's own OCI labels, environment variable names (the
//! agent strips their values) and whether the Docker socket is mounted. No name or image is
//! looked up anywhere: a container called anything at all reads the same.

use serde_json::Value;

/// The compose label naming the project a container belongs to.
const COMPOSE_PROJECT: &str = "com.docker.compose.project";
/// The compose label naming the service a container runs.
const COMPOSE_SERVICE: &str = "com.docker.compose.service";
/// The compose label listing the services a service waits for, as `service:condition:restart`.
const COMPOSE_DEPENDS_ON: &str = "com.docker.compose.depends_on";
/// The OCI image label naming the software.
const OCI_TITLE: &str = "org.opencontainers.image.title";
/// The OCI image label describing the software.
const OCI_DESCRIPTION: &str = "org.opencontainers.image.description";
/// The most environment variable names kept per container.
const MAX_ENV_NAMES: usize = 20;
/// The longest label text kept, in characters.
const MAX_LABEL_CHARS: usize = 160;

/// The most mounts and other labels kept per container.
const MAX_MOUNTS: usize = 20;
const MAX_LABELS: usize = 20;

/// Host paths every container may mount that say nothing about where its data is.
const SYSTEM_MOUNTS: &[&str] = &[
    "/etc/localtime",
    "/etc/timezone",
    "/dev",
    "/proc",
    "/sys",
    "/run",
];

/// One mount: where on the host, where in the container, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mount {
    /// The host path, or the volume's name for a named volume.
    pub source: String,
    /// The path inside the container.
    pub destination: String,
    /// `bind`, `volume` or another Docker mount type.
    pub kind: String,
    /// Whether the container may only read it.
    pub read_only: bool,
}

/// One container's wiring, as `docker inspect` recorded it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Detail {
    /// The container id.
    pub id: String,
    /// Its compose project.
    pub compose_project: Option<String>,
    /// Its compose service.
    pub compose_service: Option<String>,
    /// The compose services it waits for.
    pub compose_depends_on: Vec<String>,
    /// The container whose network stack it shares (`network_mode: container:X`), by name or id.
    pub network_of: Option<String>,
    /// The containers it is linked to.
    pub links: Vec<String>,
    /// The networks it is attached to.
    pub networks: Vec<String>,
    /// The ports its image exposes, such as `8123/tcp`.
    pub exposed_ports: Vec<String>,
    /// Its environment variable names.
    pub env_names: Vec<String>,
    /// The image's own title.
    pub title: Option<String>,
    /// The image's own description.
    pub description: Option<String>,
    /// Whether the Docker socket is mounted into it, so it can control every container.
    pub docker_socket: bool,
    /// Its mounts, without the Docker socket and system paths.
    pub mounts: Vec<Mount>,
    /// Its other labels (not compose or OCI), such as a reverse proxy's routing rules.
    pub labels: Vec<(String, String)>,
}

fn text(value: &Value, path: &[&str]) -> Option<String> {
    let mut at = value;
    for key in path {
        at = at.get(key)?;
    }
    at.as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(MAX_LABEL_CHARS).collect())
}

fn keys(value: Option<&Value>) -> Vec<String> {
    let mut out: Vec<String> = value
        .and_then(Value::as_object)
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default();
    out.sort();
    out
}

/// The wiring in `json`, the text the agent's inspect tool returned, or `None` when it is not
/// an inspect object (a cut or refused answer).
#[must_use]
pub fn parse_inspect(json: &str) -> Option<Detail> {
    let parsed: Value = serde_json::from_str(json.trim()).ok()?;
    let value = match &parsed {
        Value::Array(items) => items.first()?,
        other => other,
    };
    let label = |key: &str| text(value, &["Config", "Labels", key]);
    let network_of = text(value, &["HostConfig", "NetworkMode"])
        .and_then(|mode| mode.strip_prefix("container:").map(str::to_owned));
    let links = value
        .pointer("/HostConfig/Links")
        .and_then(Value::as_array)
        .map(|links| {
            links
                .iter()
                .filter_map(Value::as_str)
                .filter_map(|link| link.split(':').next())
                .map(|name| name.trim_start_matches('/').to_owned())
                .filter(|name| !name.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let compose_depends_on = label(COMPOSE_DEPENDS_ON)
        .map(|deps| {
            deps.split(',')
                .filter_map(|dep| dep.split(':').next())
                .map(str::trim)
                .filter(|dep| !dep.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let mut env_names: Vec<String> = value
        .pointer("/Config/Env")
        .and_then(Value::as_array)
        .map(|env| {
            env.iter()
                .filter_map(Value::as_str)
                .map(|entry| entry.split('=').next().unwrap_or(entry).to_owned())
                .filter(|name| !name.is_empty())
                .collect()
        })
        .unwrap_or_default();
    env_names.sort();
    env_names.dedup();
    env_names.truncate(MAX_ENV_NAMES);
    let mut docker_socket = false;
    let mut mounts: Vec<Mount> = Vec::new();
    for m in value
        .get("Mounts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let field = |key: &str| m.get(key).and_then(Value::as_str).unwrap_or_default();
        let kind = field("Type").to_owned();
        let source = if kind == "volume" && !field("Name").is_empty() {
            field("Name")
        } else {
            field("Source")
        };
        if source.ends_with("/docker.sock") {
            docker_socket = true;
            continue;
        }
        let system = SYSTEM_MOUNTS
            .iter()
            .any(|p| source == *p || source.starts_with(&format!("{p}/")));
        if source.is_empty() || system {
            continue;
        }
        mounts.push(Mount {
            source: source.to_owned(),
            destination: field("Destination").to_owned(),
            kind,
            read_only: m.get("RW").and_then(Value::as_bool) == Some(false),
        });
    }
    mounts.truncate(MAX_MOUNTS);
    let mut labels: Vec<(String, String)> = value
        .pointer("/Config/Labels")
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .filter(|(k, _)| {
                    !k.starts_with("com.docker.compose.") && !k.starts_with("org.opencontainers.")
                })
                .filter_map(|(k, v)| {
                    let v: String = v.as_str()?.chars().take(MAX_LABEL_CHARS).collect();
                    Some((k.clone(), v))
                })
                .collect()
        })
        .unwrap_or_default();
    labels.sort();
    labels.truncate(MAX_LABELS);
    Some(Detail {
        id: text(value, &["Id"]).unwrap_or_default(),
        compose_project: label(COMPOSE_PROJECT),
        compose_service: label(COMPOSE_SERVICE),
        compose_depends_on,
        network_of,
        links,
        networks: keys(value.pointer("/NetworkSettings/Networks")),
        exposed_ports: keys(value.pointer("/Config/ExposedPorts")),
        env_names,
        title: label(OCI_TITLE),
        description: label(OCI_DESCRIPTION),
        docker_socket,
        mounts,
        labels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_compose_wiring_network_mode_links_and_image_labels() {
        let json = r#"{
          "Id": "4f1c2d3e4f5a6b7c",
          "Name": "/gosho",
          "Config": {
            "Image": "ghcr.io/home-assistant/home-assistant:stable",
            "Env": ["TZ", "MQTT_HOST", "TZ"],
            "ExposedPorts": {"8123/tcp": {}},
            "Labels": {
              "com.docker.compose.project": "home",
              "com.docker.compose.service": "gosho",
              "com.docker.compose.depends_on": "broker:service_started:false,db:service_healthy:true",
              "org.opencontainers.image.title": "Home Assistant"
            }
          },
          "HostConfig": {"NetworkMode": "container:vpn", "Links": ["/db:/gosho/db"]},
          "NetworkSettings": {"Networks": {"home_default": {}, "proxy": {}}},
          "Mounts": [
            {"Type": "bind", "Source": "/var/run/docker.sock", "Destination": "/var/run/docker.sock"},
            {"Type": "bind", "Source": "/etc/localtime", "Destination": "/etc/localtime", "RW": false},
            {"Type": "bind", "Source": "/mnt/media", "Destination": "/media", "RW": false},
            {"Type": "volume", "Name": "gosho_config", "Source": "/var/lib/docker/volumes/gosho_config/_data", "Destination": "/config", "RW": true}
          ]
        }"#;
        let got = parse_inspect(json).unwrap();
        assert_eq!(got.compose_project.as_deref(), Some("home"));
        assert_eq!(got.compose_service.as_deref(), Some("gosho"));
        assert_eq!(got.compose_depends_on, vec!["broker", "db"]);
        assert_eq!(got.network_of.as_deref(), Some("vpn"));
        assert_eq!(got.links, vec!["db"]);
        assert_eq!(got.networks, vec!["home_default", "proxy"]);
        assert_eq!(got.exposed_ports, vec!["8123/tcp"]);
        assert_eq!(got.env_names, vec!["MQTT_HOST", "TZ"]);
        assert_eq!(got.title.as_deref(), Some("Home Assistant"));
        assert!(got.docker_socket);
        assert_eq!(
            got.mounts,
            vec![
                Mount {
                    source: "/mnt/media".to_owned(),
                    destination: "/media".to_owned(),
                    kind: "bind".to_owned(),
                    read_only: true,
                },
                Mount {
                    source: "gosho_config".to_owned(),
                    destination: "/config".to_owned(),
                    kind: "volume".to_owned(),
                    read_only: false,
                },
            ]
        );
        assert!(
            got.labels.is_empty(),
            "compose and OCI labels are read above"
        );
    }

    #[test]
    fn a_cut_or_refused_answer_reads_as_nothing() {
        assert_eq!(parse_inspect("{\"Id\": \"abc\", \"Config\": {"), None);
        assert_eq!(parse_inspect("no such container"), None);
    }
}
