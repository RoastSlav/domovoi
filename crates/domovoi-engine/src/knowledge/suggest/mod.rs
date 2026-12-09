//! Knowledge proposals about a host's containers: what each one is for and what it leans on.
//! Pure.
//!
//! Plain rules read only what Docker and systemd themselves record: a compose `depends_on`, a
//! container that shares another's network stack, a link, a service that requires or binds to
//! another. Those are certain, whatever anything is called. A model then reviews them with the whole inventory (images, compose services,
//! networks, ports, the images' own labels) and names each container's role and the
//! connections no label records. What survives becomes an inferred fact or relation the
//! owner accepts or turns down; nothing is acted on.

mod inspect;
mod review;
mod services;

use std::collections::BTreeSet;

use domovoi_core::HostId;
use domovoi_core::knowledge::SubjectRef;

pub use inspect::{Detail, Mount, parse_inspect};
pub use review::{MAX_PROPOSALS, SYSTEM_PROMPT, parse_answer, prompt};
pub use services::{MAX_SERVICES, Service, parse_services};

/// One container as the hub's last profile of its host listed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// The container's name.
    pub name: String,
    /// The image it runs.
    pub image: String,
    /// What `docker inspect` said about it, when the agent answered.
    pub detail: Option<Detail>,
}

/// Another host, so the model can connect containers across machines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neighbour {
    /// The host.
    pub host: HostId,
    /// Its name.
    pub name: String,
    /// Its containers.
    pub containers: Vec<Seen>,
}

/// What proposals about one host are drawn from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inventory {
    /// The host the proposals are about.
    pub host: HostId,
    /// Its name.
    pub host_name: String,
    /// Its containers.
    pub containers: Vec<Seen>,
    /// Its running systemd services, when the agent answered.
    pub services: Vec<Service>,
    /// The ports it answers outside loopback, as the profile lists them.
    pub listeners: Vec<String>,
    /// The other hosts.
    pub neighbours: Vec<Neighbour>,
}

/// What a proposal says about its subject.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Claim {
    /// The subject's role, 1 to 80 characters.
    Role(String),
    /// The subject needs this other subject to work.
    DependsOn(SubjectRef),
    /// The subject (a reverse proxy) sends traffic to this other subject.
    RoutesTo(SubjectRef),
    /// Where the subject keeps its data: a host path or volume it mounts, with what it holds.
    DataLocation(String),
}

/// One proposal: a claim about a host or one of its containers.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Suggestion {
    /// What it is about.
    pub subject: SubjectRef,
    /// What it says.
    pub claim: Claim,
}

/// What is already decided, so nothing is proposed twice or against the owner.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Known {
    /// Live claims, from any source: proposing them again adds nothing.
    pub held: BTreeSet<Suggestion>,
    /// Claims the owner turned down: never proposed again.
    pub refused: BTreeSet<Suggestion>,
    /// Subjects whose role the owner set: no other role is proposed for them.
    pub owner_roles: BTreeSet<SubjectRef>,
    /// The owner's own claims, shown to the model as settled.
    pub owner_said: BTreeSet<Suggestion>,
}

impl Known {
    /// Whether `suggestion` is new and allowed: not held, not turned down and, for a role,
    /// not on a subject whose role the owner set.
    #[must_use]
    pub fn admits(&self, suggestion: &Suggestion) -> bool {
        let key = normalized(suggestion);
        if self.held.contains(&key) || self.refused.contains(&key) {
            return false;
        }
        !matches!(suggestion.claim, Claim::Role(_) if self.owner_roles.contains(&suggestion.subject))
    }
}

/// `suggestion` with its role compared without case or outer spaces.
#[must_use]
pub fn normalized(suggestion: &Suggestion) -> Suggestion {
    match &suggestion.claim {
        Claim::Role(role) => Suggestion {
            subject: suggestion.subject.clone(),
            claim: Claim::Role(role.trim().to_lowercase()),
        },
        Claim::DataLocation(place) => Suggestion {
            subject: suggestion.subject.clone(),
            claim: Claim::DataLocation(place.trim().to_lowercase()),
        },
        Claim::DependsOn(_) | Claim::RoutesTo(_) => suggestion.clone(),
    }
}

/// The container on the host that `reference` names: its name (with or without the leading
/// `/` Docker writes) or its id, whole or as a prefix of at least 12 characters.
fn named<'a>(inventory: &'a Inventory, reference: &str) -> Option<&'a Seen> {
    let reference = reference.trim_start_matches('/');
    inventory.containers.iter().find(|seen| {
        seen.name == reference
            || seen.detail.as_ref().is_some_and(|d| {
                !d.id.is_empty() && reference.len() >= 12 && d.id.starts_with(reference)
            })
    })
}

/// The container running compose `service` in `project`.
fn service<'a>(inventory: &'a Inventory, project: &str, service: &str) -> Option<&'a Seen> {
    inventory.containers.iter().find(|seen| {
        seen.detail.as_ref().is_some_and(|d| {
            d.compose_project.as_deref() == Some(project)
                && d.compose_service.as_deref() == Some(service)
        })
    })
}

/// The dependencies Docker records between the host's containers: each compose `depends_on`
/// within a project, a container sharing another's network stack, and each link; and the
/// services each running service requires or binds to.
#[must_use]
pub fn hints(inventory: &Inventory) -> Vec<Suggestion> {
    let container = |name: &str| SubjectRef::Container {
        host: inventory.host,
        name: name.to_owned(),
    };
    let mut out: Vec<Suggestion> = Vec::new();
    for seen in &inventory.containers {
        let Some(detail) = &seen.detail else {
            continue;
        };
        let mut targets: Vec<&Seen> = Vec::new();
        if let Some(project) = &detail.compose_project {
            targets.extend(
                detail
                    .compose_depends_on
                    .iter()
                    .filter_map(|dep| service(inventory, project, dep)),
            );
        }
        targets.extend(detail.network_of.iter().filter_map(|r| named(inventory, r)));
        targets.extend(detail.links.iter().filter_map(|r| named(inventory, r)));
        for target in targets {
            if target.name != seen.name {
                out.push(Suggestion {
                    subject: container(&seen.name),
                    claim: Claim::DependsOn(container(&target.name)),
                });
            }
        }
    }
    let unit = |name: &str| SubjectRef::Unit {
        host: inventory.host,
        name: name.to_owned(),
    };
    for service in &inventory.services {
        for needed in &service.requires {
            let running = inventory.services.iter().any(|s| &s.name == needed);
            if running && *needed != service.name {
                out.push(Suggestion {
                    subject: unit(&service.name),
                    claim: Claim::DependsOn(unit(needed)),
                });
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn host(n: u128) -> HostId {
        HostId::from_uuid(Uuid::from_u128(n))
    }

    fn seen(name: &str, detail: Option<Detail>) -> Seen {
        Seen {
            name: name.to_owned(),
            image: "registry.local/anything".to_owned(),
            detail,
        }
    }

    fn inventory(containers: Vec<Seen>) -> Inventory {
        Inventory {
            host: host(1),
            host_name: "tyron".to_owned(),
            containers,
            services: Vec::new(),
            listeners: Vec::new(),
            neighbours: Vec::new(),
        }
    }

    fn on(name: &str) -> SubjectRef {
        SubjectRef::Container {
            host: host(1),
            name: name.to_owned(),
        }
    }

    fn compose(service: &str, depends_on: &[&str]) -> Detail {
        Detail {
            compose_project: Some("home".to_owned()),
            compose_service: Some(service.to_owned()),
            compose_depends_on: depends_on.iter().map(|d| (*d).to_owned()).collect(),
            ..Detail::default()
        }
    }

    fn depends(from: &str, to: &str) -> Suggestion {
        Suggestion {
            subject: on(from),
            claim: Claim::DependsOn(on(to)),
        }
    }

    #[test]
    fn docker_records_the_links_whatever_the_containers_are_called() {
        let got = hints(&inventory(vec![
            seen("gosho", Some(compose("app", &["db", "missing"]))),
            seen("pesho", Some(compose("db", &[]))),
            seen(
                "torrent",
                Some(Detail {
                    network_of: Some("4f1c2d3e4f5a6b7c8d9e".to_owned()),
                    links: vec!["/pesho".to_owned()],
                    ..Detail::default()
                }),
            ),
            seen(
                "vpn",
                Some(Detail {
                    id: "4f1c2d3e4f5a6b7c8d9e0f".to_owned(),
                    ..Detail::default()
                }),
            ),
            seen("bare", None),
        ]));
        assert_eq!(
            got,
            vec![
                depends("gosho", "pesho"),
                depends("torrent", "pesho"),
                depends("torrent", "vpn"),
            ]
        );
    }

    #[test]
    fn the_same_service_name_in_another_project_is_not_a_dependency() {
        let mut other = compose("db", &[]);
        other.compose_project = Some("photos".to_owned());
        let got = hints(&inventory(vec![
            seen("gosho", Some(compose("app", &["db"]))),
            seen("photos-db", Some(other)),
        ]));
        assert!(got.is_empty(), "{got:#?}");
    }

    #[test]
    fn nothing_held_turned_down_or_against_the_owner_is_admitted() {
        let role = |text: &str| Suggestion {
            subject: on("npm"),
            claim: Claim::Role(text.to_owned()),
        };
        let mut known = Known::default();
        known.refused.insert(normalized(&role("Web server")));
        assert!(!known.admits(&role("  web SERVER ")));
        assert!(known.admits(&role("Reverse proxy")));
        known.owner_roles.insert(on("npm"));
        assert!(!known.admits(&role("Reverse proxy")));
        let link = Suggestion {
            subject: on("npm"),
            claim: Claim::DependsOn(on("db")),
        };
        assert!(known.admits(&link));
        known.held.insert(link.clone());
        assert!(!known.admits(&link));
    }

    #[test]
    fn a_service_requiring_another_running_one_depends_on_it() {
        let unit = |name: &str| SubjectRef::Unit {
            host: host(1),
            name: name.to_owned(),
        };
        let service = |name: &str, requires: &[&str]| Service {
            name: name.to_owned(),
            requires: requires.iter().map(|r| (*r).to_owned()).collect(),
            ..Service::default()
        };
        let mut inv = inventory(Vec::new());
        inv.services = vec![
            service("gosho.service", &["pesho.service", "gone.service"]),
            service("pesho.service", &[]),
        ];
        assert_eq!(
            hints(&inv),
            vec![Suggestion {
                subject: unit("gosho.service"),
                claim: Claim::DependsOn(unit("pesho.service")),
            }],
            "only a running service counts, whatever it is called"
        );
    }
}
