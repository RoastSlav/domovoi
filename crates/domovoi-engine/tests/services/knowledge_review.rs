//! The model's review of a host's inventory: it reads what Docker records about each
//! container, offers no tools, and its answer comes back as checked proposals. A link Docker
//! records is kept even when the model leaves it out, and nothing the owner turned down
//! comes back.

use domovoi_core::knowledge::SubjectRef;
use domovoi_core::ports::Part;
use domovoi_engine::knowledge::suggest::{
    Claim, Detail, Inventory, Known, Mount, SYSTEM_PROMPT, Seen, Suggestion,
};

use crate::harness::{Setup, host_id, world};

fn container(name: &str) -> SubjectRef {
    SubjectRef::Container {
        host: host_id(),
        name: name.to_owned(),
    }
}

fn inventory() -> Inventory {
    let compose = |service: &str, depends_on: &[&str]| Detail {
        compose_project: Some("home".to_owned()),
        compose_service: Some(service.to_owned()),
        compose_depends_on: depends_on.iter().map(|d| (*d).to_owned()).collect(),
        ..Detail::default()
    };
    let mut gosho = compose("app", &["db"]);
    gosho.title = Some("Home Assistant".to_owned());
    gosho.mounts = vec![Mount {
        source: "/srv/gosho".to_owned(),
        destination: "/config".to_owned(),
        kind: "bind".to_owned(),
        read_only: false,
    }];
    Inventory {
        host: host_id(),
        host_name: "nas".to_owned(),
        containers: vec![
            Seen {
                name: "gosho".to_owned(),
                image: "ghcr.io/home-assistant/home-assistant:stable".to_owned(),
                detail: Some(gosho),
            },
            Seen {
                name: "pesho".to_owned(),
                image: "postgres:16".to_owned(),
                detail: Some(compose("db", &[])),
            },
        ],
        services: Vec::new(),
        listeners: vec!["0.0.0.0:8123/tcp".to_owned()],
        neighbours: Vec::new(),
    }
}

#[tokio::test]
async fn the_review_reads_docker_facts_and_keeps_recorded_links() {
    let w = world(Setup::default()).await;
    w.primary.push_text(
        r#"{"roles":[{"subject":"container:gosho","role":"Home automation (Home Assistant)"},
                     {"subject":"container:pesho","role":"PostgreSQL database"}],
            "data":[{"subject":"container:gosho","location":"/srv/gosho (configuration and history)"}]}"#,
    );
    let mut known = Known::default();
    known.refused.insert(Suggestion {
        subject: container("pesho"),
        claim: Claim::Role("postgresql database".to_owned()),
    });

    let got = w
        .triage
        .review_knowledge(&inventory(), &known)
        .await
        .unwrap();

    assert_eq!(
        got,
        vec![
            Suggestion {
                subject: container("gosho"),
                claim: Claim::Role("Home automation (Home Assistant)".to_owned()),
            },
            Suggestion {
                subject: container("gosho"),
                claim: Claim::DependsOn(container("pesho")),
            },
            Suggestion {
                subject: container("gosho"),
                claim: Claim::DataLocation("/srv/gosho (configuration and history)".to_owned()),
            },
        ],
        "the compose link is kept and the turned-down role is not proposed"
    );
    let requests = w.primary.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].system, SYSTEM_PROMPT);
    assert!(requests[0].tools.is_empty(), "the review offers no tools");
    let sent: String = requests[0]
        .messages
        .iter()
        .flat_map(|m| m.parts.iter())
        .filter_map(|p| match p {
            Part::Text(t) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    assert!(sent.contains("compose home/app"), "{sent}");
    assert!(sent.contains("image title \"Home Assistant\""), "{sent}");
    assert!(sent.contains("/srv/gosho -> /config (bind)"), "{sent}");
    assert!(
        sent.contains("- container:gosho depends_on container:pesho"),
        "{sent}"
    );
}
