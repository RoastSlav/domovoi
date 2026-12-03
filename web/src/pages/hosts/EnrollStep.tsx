/**
 * Steps 3 and 4 of adding a host: the commands to run, with the fingerprint and a countdown, and
 * then waiting for the agent until it connects, the code expires, or the owner leaves.
 */
import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { Link } from "react-router";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";
import { Icon } from "../../ui/icons";
import { Button, StatusText } from "../../ui/kit";
import { StitchWriting } from "../../ui/Stitch";
import { CommandBlock } from "./CommandBlock";
import { enrollSteps, type Place } from "./enroll";
import styles from "./AddHost.module.css";

/** Seconds left until `iso`, ticking every second. */
function useSecondsLeft(iso: string): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, []);
  return Math.max(0, Math.round((new Date(iso).getTime() - now) / 1000));
}

/** Whether the host has a newly connected agent since `since` (ms), polled every 2 s. */
function useArrival(name: string, since: number, watching: boolean) {
  const host = useQuery({
    queryKey: [...keys.hosts, "arrival", name],
    queryFn: () => unwrap(api.GET("/api/v1/hosts/{name}", { params: { path: { name } } })),
    refetchInterval: watching ? 2000 : false,
  });
  const h = host.data?.host;
  // A re-enrolled host may still show its old agent; only a connection after the invite counts.
  const arrived = Boolean(
    h?.connected && h.connected_since && new Date(h.connected_since).getTime() >= since - 5000,
  );
  return { arrived, host: h };
}

/** The commands for `place`, then the wait for the agent. */
export function EnrollStep({
  invite,
  createdAt,
  name,
  place,
  onNewCode,
  onAnother,
  onArrived,
  pending,
}: {
  invite: Schemas["InviteDto"];
  createdAt: number;
  name: string;
  place: Place;
  onNewCode: () => void;
  onAnother: () => void;
  /** Called once when the agent has connected, so the steps above can tick the last one. */
  onArrived: () => void;
  pending: boolean;
}) {
  const left = useSecondsLeft(invite.expires_at);
  const { arrived, host } = useArrival(name, createdAt, left > 0);
  const expired = left === 0 && !arrived;
  useEffect(() => {
    if (arrived) onArrived();
  }, [arrived, onArrived]);

  if (arrived && host) {
    return (
      <div className={styles.step} aria-live="polite">
        <h2 className={styles.stepTitle}>
          <Icon name="ok" draw size={22} className={styles.okIcon} />
          {name} is connected
        </h2>
        <p>
          Its agent reports to this hub now{host.version ? `, version ${host.version}` : ""}. The
          first scan runs in the next minute; findings it makes are marked so you can decide on
          each.
        </p>
        <div className={styles.actions}>
          <Link className={styles.primaryLink} to={`/hosts/${name}`}>
            Open {name}
          </Link>
          <Link className={styles.inlineLink} to={`/incidents?tab=all&host=${name}`}>
            See its findings
          </Link>
          <Button variant="link" onClick={onAnother}>
            Add another host
          </Button>
        </div>
      </div>
    );
  }

  return (
    <div className={styles.step} aria-labelledby="step-run">
      <h2 id="step-run" className={styles.stepTitle}>
        Run this on {name}
      </h2>
      {enrollSteps(invite, name, place).map((s) => (
        <CommandBlock key={s.command} what={s.what} command={s.command} />
      ))}
      {invite.warning && (
        <p className={styles.warning} role="note">
          <Icon name="alert" />
          <span>{invite.warning}</span>
        </p>
      )}
      <dl className={styles.facts}>
        <div>
          <dt>Hub fingerprint</dt>
          <dd>
            <code>{invite.fingerprint}</code>
            <small>The agent prints the same value when it connects; check that they match.</small>
          </dd>
        </div>
        <div>
          <dt>Code expires</dt>
          <dd>
            {expired ? (
              <StatusText tone="ochre" icon="clock">
                Expired
              </StatusText>
            ) : (
              <span className={styles.countdown}>
                in {Math.floor(left / 60)}:{String(left % 60).padStart(2, "0")}
              </span>
            )}
            <small>It works once. Nothing stores it; leaving this page forgets it.</small>
          </dd>
        </div>
      </dl>
      <div className={styles.waiting} aria-live="polite">
        {expired ? (
          <>
            <span>This code has expired before an agent used it.</span>
            <Button
              variant="primary"
              onClick={onNewCode}
              disabledReason={pending ? "Making a new code…" : undefined}
            >
              Make a new code
            </Button>
          </>
        ) : (
          <>
            <StitchWriting label="Waiting for the agent" />
            <span>Waiting for the agent to connect…</span>
          </>
        )}
      </div>
    </div>
  );
}
