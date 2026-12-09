# Knowledge

Knowledge is what you tell Domovoi about your servers: the role of a host, who owns it, what a container depends on, how a host is reached and when it may be restarted. Each statement is a **fact**. Checks see what a machine reports; facts record what is true about it, who said so and how old that is.

## What a fact is

A fact has:

- a **subject**: `host:<uuid>`, `container:<host>/<name>`, `unit:<host>/<name>` or `entity:<uuid>`;
- a **predicate**, from a closed list: `role`, `criticality`, `owner_note`, `depends_on`, `management_path`, `maintenance_window`, `backup_location`, `data_location`, `never_restart`, `trusted_cidr` and `host_platform`;
- a **value**;
- a **source**: `user`, `discovered`, `integration`, `inferred` or `imported`;
- a **status**: `current`, `stale`, `disputed`, `superseded` or `retracted`;
- its times: when it was observed, when it stops being valid, and when it was last verified;
- an **evidence** reference, and the fact it supersedes, if any.

Facts have no numeric confidence. The source and the status say how far to trust a fact.

## Freshness

Each predicate has a staleness period. Past it, a fact reads as **stale**:

| Predicate | Stale after |
| --- | --- |
| `role`, `criticality`, `depends_on` | 180 days |
| `owner_note`, `never_restart` | 365 days |
| `management_path`, `trusted_cidr` | 30 days |
| `maintenance_window` | 7 days |
| `backup_location`, `data_location` | 90 days |
| `host_platform` | 14 days |

## Who may assert what

- Only the signed-in owner can write a `user` fact.
- Checks, skills and integrations write `discovered`, `integration` and `imported` facts.
- Domovoi's own conclusions are `inferred`. An inferred fact becomes a `user` fact only when the owner accepts it.

## Disputes

`role`, `criticality`, `never_restart` and `host_platform` take one value at a time. When two current facts give different values for one of them, from different sources, both become **disputed**. They stay disputed until the owner asserts one value, or the sources agree.

## Safety-critical predicates

`management_path` and `trusted_cidr` count only while they are current and owner-sourced. Observation never revives a stale one:

- a stale `trusted_cidr` is brought back only when the owner re-verifies it;
- a stale `management_path` is brought back only when the owner confirms it (see [Management paths](#management-paths)).

Writing, accepting or verifying either predicate needs the admin password. Retracting does not.

## Retraction

Retracting a fact removes it from search and from everything sent to a model, at once. Its value is cleared after `retracted_facts_days` (30 days by default). A tombstone stays, with the id, subject, predicate, source, status, actor and timestamps, so you can see that the fact existed and who retracted it.

Backups keep the content of a retracted fact until they rotate out. A restored backup brings it back until the next purge clears it again. See [Retention](../guide/retention.md#what-deletion-guarantees).

Relations follow the same rule: retracting one removes it at once, and its content is cleared on the same schedule.

## Journal and audit

Journal and audit entries never contain fact values. They name the fact by its id and record what changed.

Confirming a management path writes `knowledge.management_path.confirmed`. A confirmation that is refused writes `knowledge.management_path.confirm_refused` with who asked, the host, the path (as `fact:<id>`) and the reason: the helper does not cover it, coverage cannot be verified, the fact changed meanwhile, or it is not a live fact of yours. A wrong or locked-out password is refused before that and is not in this row; the hub logs it, as for every other action that asks for the password again.

## The Knowledge page

Open **Knowledge** in the sidebar. It has three tabs, **Facts**, **Notes** and **Past work**. The
host and the words in the search field at the top narrow every tab, and the tab, the host and the
words are in the page's address, so a view survives a reload and can be shared.

### Facts

**Needs you** comes first and lists only what is waiting for you, in this order:

- **Disputes**: two sources give different values. Each value has **Keep this**; keeping one
  settles the dispute in your name.
- **Proposals**: facts Domovoi inferred. **Make it mine** saves a new fact in your name and keeps
  the original as history. **Not true…** turns it down; Domovoi may propose it again if it sees it
  again.
- **Re-checks**: your own facts past their staleness period. **Still true** marks one as checked
  today. **No longer true…** withdraws it.

Each decision is made where it stands, and the row folds away when it is done. When nothing is
left, the section closes and says what your last decision did.

**How your setup fits together** follows it when triage proposed a relation while linking one
incident to its cause ("plexmediaserver.service needs nvidia-cdi-refresh.service"). **It
does** makes the relation yours; from then on it links incidents about its two ends without a
model, in either order (see [When one incident causes another](incidents.md#when-one-incident-causes-another)).
**It does not** withdraws it, and it is not proposed again. Confirming the cause on the incident
itself does the same as **It does**. Through the API, `POST /api/v1/knowledge/relations/{id}/accept`
makes a relation yours.

**What Domovoi knows** has one row per host, saying how many facts and links it holds and how much
of it is weak (inferred, old or disputed). Hosts with something weak come first. A row opens into
the host's own facts, then each container's and service's, then the links that touch the host,
written as sentences ("photos-db depends on nas"). Each fact says where it came from: you, a check
or skill, Domovoi's own inference, or the integration that wrote it by name. Things you named
yourself, such as a VPN, close the list. Searching opens every host that matches.

A fact's row opens to its history. **Withdraw…** retracts a fact and **Remove…** retracts a link;
both ask you to confirm, and neither needs the password.

**Tell Domovoi…** opens one form for everything you can state: a fact about a host, a container, a
service or a named thing; a link between two of them; or a new named thing. A management path or a
trusted network asks for your password first, because Domovoi may use those for safety decisions.
A wrong password changes nothing, and too many wrong tries make you wait. So do **Make it mine**,
**Keep this** and **Still true** on those two kinds.

### Notes and Past work

**Notes** lists your runbooks; see [Notes](../guide/notes.md). **Past work** lists finished
operations with their problem and cause. You can narrow it to how they ended and sort it by newest,
oldest or, while searching, best match. The filter and the order apply to the 50 results the hub
returns for the search.

### On a host's page

A host's **Knowledge** tab shows the same rows for that host alone: what needs you about it, its
facts and links, and its notes together with the notes for every host. It has **Tell Domovoi…**,
**New note** and **Open in Knowledge**.

## Management paths

A management path records how a host is reached for management. Because a wrong path can lock you out, it counts only when it is current and confirmed by the owner.

A confirmation needs a verified, fresh helper attestation that shows the path covered. If the hub cannot verify that, the confirmation is refused with the reason, such as "the helper's key is not pinned", "the helper has not sent an attestation", "the helper's attestation is too old" or "the helper's attestation does not cover this path". Pin the helper's key and check the attestation first: see [Helper key and attestation](../guide/helper.md). Monitoring and work you approve by hand are not affected. The hub keeps the last such refusal, with its time, and the path's row on the Management paths page shows it until the path is confirmed. A value that is not a network is refused before any password is asked for.

### Management paths on a host's page

A host's **Safety** tab lists its management paths, each with its state, source, freshness and who
confirmed it, and lets you confirm one, or confirm it again when it is stale. Confirming asks for
your password and lasts 30 days. Add a path with **Tell Domovoi…**; accept one Domovoi found from
**Needs you**, and withdraw a wrong one from its row on the Knowledge page.

The tab also says whether unattended containment is blocked on the host and why: no paths, paths
Domovoi found that you have not accepted, paths not confirmed, or stale paths. It only reports what
the hub knows. It never says an action is allowed, and monitoring and actions you approve yourself
are not affected.

## Host profiles and facts

A host's profile is the hub's own record, not a note (see [Hub and agents](hub-and-agent.md)). Its machine description (host name, operating system, kernel, architecture, CPU count and memory) is also recorded as a `discovered` `host_platform` fact. Containers, ports and skills stay in the profile, because they are inventory rather than knowledge.

## Proposals from your hosts

Once a day, 15 minutes after the hub starts and every 24 hours after that, Domovoi looks at each host whose profile changed since its last look, or that it has not looked at for a week. It needs triage and a model; without them nothing is proposed.

For each container in the profile it asks the agent for `docker inspect` and reads only what Docker records: the compose project, service and `depends_on`, a `network_mode: container:<name>`, links, networks, exposed ports, mounts (without system paths and the Docker socket), the image's own `org.opencontainers.image.title` and `description` labels, other labels such as routing rules, environment variable names (the agent never sends their values) and whether the Docker socket is mounted. Nothing is looked up by container or image name, so a container called anything at all is read the same way.

Three links are certain and are proposed as they are: a compose `depends_on` within one project, a container that shares another's network stack, and a link. The model then reviews the host with all of the above, the folders several containers mount, the ports the host answers, the other hosts and their containers, what you already settled and what you turned down. It proposes:

- a `role` for each container whose image, labels, ports or mounts make its purpose clear, and for the host itself;
- `depends_on` relations, also across hosts;
- `routes_to` relations from a reverse proxy to the apps it serves;
- a `data_location` for where a container keeps what matters, which must be a host folder or volume the container really mounts.

The model call goes through the same admission as a question: it counts against the hourly model runs and the monthly budget, and never uses the runs kept for incidents. Its answer is only data. What survives the checks is recorded as `inferred` knowledge and shows under **Needs you** (roles and data locations) and **How your setup fits together** (relations). Nothing you turned down is proposed again, no role is proposed where you set one, and anything already known is left alone.
