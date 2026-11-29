/** Home's footer: when the next digest goes out (with a preview) and how many agents report. */
import { useQuery } from "@tanstack/react-query";
import { useId, useState } from "react";
import { api, unwrap, type Schemas } from "../../api/client";
import { useLiveState } from "../../api/events";
import { Icon } from "../../ui/icons";
import { Button, Panel } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { clock } from "../attention/format";
import styles from "./HomeFooter.module.css";

function Preview({ digest }: { digest: Schemas["DigestPreview"] }) {
  if (digest.hosts.length === 0) {
    return <EmptyState>The digest has nothing to say yet.</EmptyState>;
  }
  return (
    <ul className={styles.hosts}>
      {digest.hosts.map((host) => (
        <li key={host.host}>
          <strong>{host.host}</strong>
          {host.quiet ? (
            <p className={styles.quiet}>Quiet</p>
          ) : (
            <ul>
              {host.lines.map((line, i) => (
                <li key={i}>{line}</li>
              ))}
            </ul>
          )}
        </li>
      ))}
    </ul>
  );
}

/** The footer line under the two columns. */
export function HomeFooter({ hosts }: { hosts: readonly Schemas["HostDto"][] }) {
  const [open, setOpen] = useState(false);
  const previewId = useId();
  const live = useLiveState();
  const digest = useQuery({
    queryKey: ["digest", "preview"],
    queryFn: () => unwrap(api.GET("/api/v1/digest/preview")),
    staleTime: 300_000,
    refetchInterval: false,
  });

  const agents = hosts.filter((host) => host.agent_enrolled || host.connected);
  const reporting = agents.filter((host) => host.connected).length;
  const next = digest.data?.next_send_at;

  return (
    <footer className={styles.footer}>
      <div className={styles.line}>
        <span className={styles.digest}>
          <Icon name="digest" />
          {digest.isPending
            ? "Reading the digest schedule…"
            : digest.isError
              ? "The digest schedule could not be read"
              : next
                ? `Next digest ${clock(next)}`
                : "The digest is off"}
          {" · "}
          <Button
            variant="link"
            onClick={() => setOpen((value) => !value)}
            aria-expanded={open}
            aria-controls={previewId}
          >
            {open ? "Hide preview" : "Preview"}
          </Button>
        </span>
        <span className={styles.agents}>
          <Icon
            name={live === "live" ? "ok" : "clock"}
            className={live === "live" ? styles.ok : undefined}
          />
          {live === "live" ? "Hub connected" : "Connecting to the hub"} · {reporting} of{" "}
          {agents.length} {agents.length === 1 ? "agent" : "agents"} reporting
        </span>
      </div>
      {open && (
        <Panel className={styles.preview} id={previewId} aria-label="Digest preview">
          {digest.isPending ? (
            <Loading label="Building the digest" />
          ) : digest.isError ? (
            <LoadError error={digest.error} onRetry={() => void digest.refetch()} />
          ) : (
            <Preview digest={digest.data} />
          )}
        </Panel>
      )}
    </footer>
  );
}
