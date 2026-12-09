//! The review prompt and the parsing of the model's answer.

use domovoi_core::HostId;
use uuid::Uuid;

use super::super::Neighbour;
use super::*;

fn host(n: u128) -> HostId {
    HostId::from_uuid(Uuid::from_u128(n))
}

fn inventory() -> Inventory {
    let seen = |name: &str, image: &str| Seen {
        name: name.to_owned(),
        image: image.to_owned(),
        detail: None,
    };
    Inventory {
        host: host(1),
        host_name: "tyron".to_owned(),
        containers: vec![
            seen("npm", "jc21/nginx-proxy-manager"),
            seen("sonarr", "sonarr"),
        ],
        services: Vec::new(),
        listeners: vec!["0.0.0.0:443/tcp".to_owned()],
        neighbours: vec![Neighbour {
            host: host(2),
            name: "kuker".to_owned(),
            containers: vec![seen("prometheus", "prom/prometheus")],
        }],
    }
}

fn container(h: u128, name: &str) -> SubjectRef {
    SubjectRef::Container {
        host: host(h),
        name: name.to_owned(),
    }
}

#[test]
fn the_answer_becomes_checked_proposals_for_this_host() {
    let text = r#"Here you go: ```json
{"roles":[{"subject":"container:npm","role":"Reverse proxy (Nginx Proxy Manager)"},
      {"subject":"host","role":"Media server"},
      {"subject":"container:ghost","role":"Made up"},
      {"subject":"container:kuker/prometheus","role":"Not this host"},
      {"subject":"container:sonarr","role":""}],
 "depends_on":[{"from":"container:npm","to":"container:sonarr"},
           {"from":"container:kuker/prometheus","to":"container:npm"},
           {"from":"container:npm","to":"container:npm"},
           {"from":"container:tyron/sonarr","to":"container:kuker/prometheus"}]}
```"#;
    let got = parse_answer(&inventory(), text).unwrap();
    assert_eq!(
        got,
        vec![
            Suggestion {
                subject: SubjectRef::Host(host(1)),
                claim: Claim::Role("Media server".to_owned()),
            },
            Suggestion {
                subject: container(1, "npm"),
                claim: Claim::Role("Reverse proxy (Nginx Proxy Manager)".to_owned()),
            },
            Suggestion {
                subject: container(1, "npm"),
                claim: Claim::DependsOn(container(1, "sonarr")),
            },
            Suggestion {
                subject: container(1, "sonarr"),
                claim: Claim::DependsOn(container(2, "prometheus")),
            },
        ]
    );
}

fn mount(source: &str) -> super::super::Mount {
    super::super::Mount {
        source: source.to_owned(),
        destination: "/data".to_owned(),
        kind: "bind".to_owned(),
        read_only: false,
    }
}

#[test]
fn data_must_be_a_folder_the_container_mounts_and_routes_are_links() {
    let mut inventory = inventory();
    inventory.containers[1].detail = Some(Detail {
        mounts: vec![mount("/mnt/media"), mount("sonarr_config")],
        ..Detail::default()
    });
    let text = r#"{"data":[
        {"subject":"container:sonarr","location":"/mnt/media/tv (series library)"},
        {"subject":"container:sonarr","location":"/srv/elsewhere (not mounted)"},
        {"subject":"container:npm","location":"/mnt/media (npm mounts nothing)"}],
      "routes_to":[{"from":"container:npm","to":"container:sonarr"}]}"#;
    let got = parse_answer(&inventory, text).unwrap();
    assert_eq!(
        got,
        vec![
            Suggestion {
                subject: container(1, "npm"),
                claim: Claim::RoutesTo(container(1, "sonarr")),
            },
            Suggestion {
                subject: container(1, "sonarr"),
                claim: Claim::DataLocation("/mnt/media/tv (series library)".to_owned()),
            },
        ]
    );
}

#[test]
fn folders_shared_by_containers_are_listed_with_who_mounts_them() {
    let mut inventory = inventory();
    inventory.containers[0].detail = Some(Detail {
        mounts: vec![mount("/mnt/media/tv")],
        ..Detail::default()
    });
    inventory.containers[1].detail = Some(Detail {
        mounts: vec![mount("/mnt/media"), mount("sonarr_config")],
        ..Detail::default()
    });
    let text = prompt(&inventory, &[], &Known::default());
    assert!(text.contains("- /mnt/media: npm, sonarr"), "{text}");
    assert!(!text.contains("- sonarr_config:"), "{text}");
}

#[test]
fn an_answer_without_json_is_an_error() {
    assert!(parse_answer(&inventory(), "I cannot help with that.").is_err());
}

#[test]
fn the_prompt_lists_the_inventory_hints_and_what_was_turned_down() {
    let mut known = Known::default();
    known.refused.insert(Suggestion {
        subject: container(1, "sonarr"),
        claim: Claim::Role("web server".to_owned()),
    });
    known.owner_said.insert(Suggestion {
        subject: container(1, "npm"),
        claim: Claim::Role("Edge proxy".to_owned()),
    });
    let hints = vec![Suggestion {
        subject: container(1, "npm"),
        claim: Claim::DependsOn(container(2, "prometheus")),
    }];
    let mut inventory = inventory();
    inventory.containers[0].detail = Some(Detail {
        compose_project: Some("edge".to_owned()),
        compose_service: Some("proxy".to_owned()),
        exposed_ports: vec!["443/tcp".to_owned()],
        title: Some("Nginx Proxy Manager".to_owned()),
        docker_socket: true,
        ..Detail::default()
    });
    let text = prompt(&inventory, &hints, &known);
    assert!(
        text.contains(
            "- npm: image jc21/nginx-proxy-manager; compose edge/proxy; exposes 443/tcp; \
             image title \"Nginx Proxy Manager\"; mounts the Docker socket"
        ),
        "{text}"
    );
    assert!(text.contains("- sonarr: image sonarr\n"), "{text}");
    assert!(text.contains("- 0.0.0.0:443/tcp"), "{text}");
    assert!(text.contains("Other host kuker runs: prometheus"), "{text}");
    assert!(
        text.contains("- container:npm depends_on container:kuker/prometheus"),
        "{text}"
    );
    assert!(text.contains("- container:npm role: Edge proxy"), "{text}");
    assert!(
        text.contains("- container:sonarr role: web server"),
        "{text}"
    );
}

#[test]
fn a_native_service_is_reviewed_by_what_systemd_records() {
    use super::super::Mount;
    use super::super::services::Service;
    let mut inventory = inventory();
    inventory.services = vec![Service {
        name: "gosho.service".to_owned(),
        description: Some("Media server".to_owned()),
        user: Some("media".to_owned()),
        folders: vec!["/mnt/library".to_owned(), "/var/lib/gosho".to_owned()],
        program: Some("/usr/lib/gosho/server".to_owned()),
        ..Service::default()
    }];
    inventory.containers[1].detail = Some(Detail {
        mounts: vec![Mount {
            source: "/mnt/library/series".to_owned(),
            destination: "/tv".to_owned(),
            kind: "bind".to_owned(),
            read_only: false,
        }],
        ..Detail::default()
    });
    let text = prompt(&inventory, &[], &Known::default());
    assert!(
        text.contains(
            "- gosho.service: says \"Media server\"; runs /usr/lib/gosho/server; as media; \
             works in /mnt/library /var/lib/gosho"
        ),
        "{text}"
    );
    assert!(
        text.contains("- /mnt/library: sonarr, unit:gosho.service"),
        "{text}"
    );
    let unit = SubjectRef::Unit {
        host: host(1),
        name: "gosho.service".to_owned(),
    };
    let answer = r#"{"roles":[{"subject":"unit:gosho.service","role":"Media server"},
                            {"subject":"unit:other.service","role":"Not running"}],
        "depends_on":[{"from":"container:sonarr","to":"unit:gosho.service"}],
        "data":[{"subject":"unit:gosho.service","location":"/var/lib/gosho (library database)"},
                {"subject":"unit:gosho.service","location":"/etc/passwd (not its folder)"}]}"#;
    assert_eq!(
        parse_answer(&inventory, answer).unwrap(),
        vec![
            Suggestion {
                subject: container(1, "sonarr"),
                claim: Claim::DependsOn(unit.clone()),
            },
            Suggestion {
                subject: unit.clone(),
                claim: Claim::Role("Media server".to_owned()),
            },
            Suggestion {
                subject: unit,
                claim: Claim::DataLocation("/var/lib/gosho (library database)".to_owned()),
            },
        ]
    );
}
