/** The top of a host: its link, what waits on it, and Re-enroll and Revoke agent. */
import { useState, type FormEvent } from "react";
import { Link, useNavigate } from "react-router";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Icon } from "../../ui/icons";
import { Button, Panel, StatusText, Tag } from "../../ui/kit";
import { Result } from "../incidents/Result";
import { Time } from "../incidents/Time";
import { firstScanFindingsPath } from "./FirstScanReview";
import { parseProfile } from "./profile";
import { useHostCommands, useProfile } from "./queries";
import { HostIconPicker } from "./HostIconPicker";
import { kindWord, linkLook } from "./tone";
import styles from "./HostPage.module.css";

type Host = Schemas["HostDto"];

/** The agent's version and protocol in words, naming a mismatch plainly. */
function agentLine(host: Host): string {
  if (host.protocol_state === "incompatible") {
    return `Speaks protocol ${host.reported_protocol ?? "?"}; this hub speaks ${host.hub_protocol}. Upgrade the agent.`;
  }
  if (host.version) return host.outdated ? `${host.version}, older than the hub` : host.version;
  return host.reported_release ?? "Not reported";
}

/** The host header panel. */
export function HostHeader({ host }: { host: Host }) {
  const navigate = useNavigate();
  const { revoke } = useHostCommands(host.name);
  const [open, setOpen] = useState(false);
  const [typed, setTyped] = useState("");
  const link = linkLook(host);
  const profile = useProfile(host.name);
  const parsed = profile.data ? parseProfile(profile.data) : null;
  const machine = [parsed?.system?.replace(/,\s*kernel\s+.*/, ""), parsed?.hardware]
    .filter(Boolean)
    .join(" · ");
  const missing = typed !== host.name ? `Type ${host.name} to confirm.` : undefined;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (missing) return;
    revoke.mutate(typed, { onSuccess: () => setOpen(false) });
  };

  return (
    <Panel
      as="section"
      level={link.tone === "red" ? 2 : 1}
      className={styles.header}
      aria-labelledby="host-title"
    >
      <Link to="/hosts" className={styles.back}>
        <Icon name="back" />
        Hosts
      </Link>
      <div className={styles.identity}>
        <HostIconPicker host={host} tone={link.tone} status={link.label} />
        <div className={styles.identityText}>
          <h1 id="host-title" className={styles.title}>
            {host.name}
          </h1>
          <div className={styles.statusLine}>
            <Tag tone={link.tone} icon={link.icon}>
              {link.label}
            </Tag>
            <span className={styles.soft}>{kindWord(host.kind)}</span>
            {machine && <span className={styles.soft}>{machine}</span>}
          </div>
        </div>
      </div>
      <dl className={styles.times}>
        <div>
          <dt>Agent</dt>
          <dd>{agentLine(host)}</dd>
        </div>
        <div>
          <dt>{host.connected ? "Connected" : "Last seen"}</dt>
          <dd>
            {host.connected && host.connected_since ? (
              <Time at={host.connected_since} />
            ) : host.last_seen ? (
              <Time at={host.last_seen} />
            ) : (
              "Not since the hub started"
            )}
          </dd>
        </div>
        <div>
          <dt>Open incidents</dt>
          <dd>
            {host.open_incidents > 0 ? (
              <Link className={styles.inlineLink} to={`/incidents?tab=all&host=${host.name}`}>
                {host.open_incidents}
              </Link>
            ) : (
              "None"
            )}
          </dd>
        </div>
        {host.first_scan_waiting > 0 && (
          <div>
            <dt>First scan</dt>
            <dd>
              <Link className={styles.inlineLink} to={firstScanFindingsPath(host.name)}>
                <StatusText tone="ochre" icon="attention">
                  {host.first_scan_waiting} to review
                </StatusText>
              </Link>
            </dd>
          </div>
        )}
      </dl>
      {host.kind !== "external" && (
        <div className={styles.controls}>
          <div className={styles.controlRow}>
            <Button icon="key" onClick={() => navigate(`/hosts/new?host=${host.name}`)}>
              {host.agent_enrolled ? "Re-enroll…" : "Enroll an agent…"}
            </Button>
            {host.agent_enrolled && (
              <Button
                icon="close"
                aria-expanded={open}
                onClick={() => {
                  revoke.reset();
                  setOpen(!open);
                }}
              >
                Revoke agent…
              </Button>
            )}
          </div>
          <Collapse open={open}>
            <form className={styles.form} onSubmit={submit} aria-label="Revoke the agent">
              <p>
                The agent disconnects now and can never connect with its key again. The host, its
                history, incidents and notes stay; enroll a new agent to watch it again.
              </p>
              <label className={styles.field}>
                <span>
                  Type <code>{host.name}</code> to confirm
                </span>
                <input
                  value={typed}
                  autoComplete="off"
                  spellCheck={false}
                  onChange={(e) => setTyped(e.target.value)}
                />
              </label>
              <div className={styles.formActions}>
                <Button
                  type="submit"
                  variant="danger"
                  icon="close"
                  disabledReason={revoke.isPending ? "Revoking…" : missing}
                >
                  Revoke the agent
                </Button>
                <Button variant="link" onClick={() => setOpen(false)}>
                  Keep it
                </Button>
              </div>
            </form>
          </Collapse>
          <div aria-live="polite">
            <Result of={revoke} success="Revoked. The agent is disconnected for good." />
          </div>
        </div>
      )}
    </Panel>
  );
}
