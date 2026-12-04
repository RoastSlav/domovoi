/**
 * The host's safety controls: the helper's trust, the management paths a block must never cut,
 * and containment readiness with every block held. Approvals of blocks live on operations.
 */
import { useState } from "react";
import { Link } from "react-router";
import { localizeTimes } from "../../ui/localTimes";
import { Button, Panel, SectionHeading, StatusText } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { Result } from "../incidents/Result";
import { Time } from "../incidents/Time";
import { HelperPanel } from "./HelperPanel";
import { useContainment, useHostCommands, useManagementPaths, useSelftest } from "./queries";
import { blockLook, gateLook, pathLook, selftestLook } from "./tone";
import styles from "./HostPage.module.css";

function Paths({ name }: { name: string }) {
  const paths = useManagementPaths(name);
  const { confirmPath } = useHostCommands(name);
  const [confirming, setConfirming] = useState<string | null>(null);
  const [password, setPassword] = useState("");
  if (paths.isPending) return <Loading label="Reading the management paths" delay={300} />;
  if (paths.isError) return <LoadError error={paths.error} onRetry={() => void paths.refetch()} />;
  const p = paths.data;
  return (
    <section aria-labelledby="paths-title">
      <SectionHeading id="paths-title" note="how you reach this host; a block never cuts these">
        Management paths
      </SectionHeading>
      <Panel className={styles.card}>
        {!p.coverage_available && (
          <p className={styles.soft}>
            Paths cannot be confirmed now: the helper's coverage is not verified.
          </p>
        )}
        {p.paths.length === 0 ? (
          <EmptyState>No management paths are known for this host yet.</EmptyState>
        ) : (
          <ul className={styles.list}>
            {p.paths.map((path) => {
              const look = pathLook(path.state);
              const id = path.fact.id;
              return (
                <li key={id}>
                  <span className={styles.meta}>
                    <code>
                      {String(
                        typeof path.fact.value === "string"
                          ? path.fact.value
                          : JSON.stringify(path.fact.value),
                      )}
                    </code>
                    <StatusText tone={look.tone} icon={look.icon}>
                      {look.label}
                    </StatusText>
                    {path.state !== "confirmed" && p.coverage_available && (
                      <Button
                        variant="link"
                        onClick={() => {
                          confirmPath.reset();
                          setConfirming(confirming === id ? null : id);
                        }}
                      >
                        Confirm…
                      </Button>
                    )}
                  </span>
                  {confirming === id && (
                    <form
                      className={styles.inlineForm}
                      onSubmit={(e) => {
                        e.preventDefault();
                        if (password)
                          confirmPath.mutate(
                            { id, body: { expected_version: path.fact.version, password } },
                            { onSuccess: () => setConfirming(null) },
                          );
                      }}
                    >
                      <label className={styles.field}>
                        <span>Your password, to confirm you reach the host this way</span>
                        <input
                          type="password"
                          autoComplete="current-password"
                          value={password}
                          onChange={(e) => setPassword(e.target.value)}
                        />
                      </label>
                      <Button
                        type="submit"
                        variant="primary"
                        disabledReason={
                          confirmPath.isPending
                            ? "Confirming…"
                            : password
                              ? undefined
                              : "Enter your password."
                        }
                      >
                        Confirm path
                      </Button>
                    </form>
                  )}
                </li>
              );
            })}
          </ul>
        )}
        <Result of={confirmPath} success="Confirmed. It stays confirmed for 30 days." />
      </Panel>
    </section>
  );
}

function Containment({ name }: { name: string }) {
  const status = useContainment(name);
  const selftest = useSelftest(name);
  const { refreshContainment } = useHostCommands(name);
  if (status.isPending) return <Loading label="Reading containment" delay={300} />;
  if (status.isError)
    return <LoadError error={status.error} onRetry={() => void status.refetch()} />;
  const c = status.data;
  const gate = gateLook(c.gate?.state);
  const test = selftest.data ? selftestLook(selftest.data.state) : null;
  return (
    <section aria-labelledby="containment-title">
      <SectionHeading id="containment-title" note="as the helper said at the last refresh">
        Containment
      </SectionHeading>
      <Panel className={styles.card}>
        {!c.available ? (
          <EmptyState>Containment is off on this hub.</EmptyState>
        ) : (
          <>
            <dl className={styles.factGrid}>
              <div>
                <dt>Blocking</dt>
                <dd>
                  <StatusText tone={gate.tone} icon={gate.icon}>
                    {gate.label}
                  </StatusText>
                  {c.gate?.reason && <small>{localizeTimes(c.gate.reason)}</small>}
                </dd>
              </div>
              {test && (
                <div>
                  <dt>Firewall self-test</dt>
                  <dd>
                    <StatusText tone={test.tone} icon={test.icon}>
                      {test.label}
                    </StatusText>
                    {selftest.data?.reason && <small>{selftest.data.reason}</small>}
                  </dd>
                </div>
              )}
              {c.observed_at && (
                <div>
                  <dt>Last refreshed</dt>
                  <dd>
                    <Time at={c.observed_at} />
                  </dd>
                </div>
              )}
            </dl>
            <Button
              icon="verified"
              onClick={() => refreshContainment.mutate()}
              disabledReason={refreshContainment.isPending ? "Asking the helper…" : undefined}
            >
              Refresh from the helper
            </Button>
            <Result of={refreshContainment} success="Refreshed." />
            <h3 className={styles.subhead}>Blocks</h3>
            {c.blocks.length === 0 ? (
              <EmptyState>No source has been blocked on this host.</EmptyState>
            ) : (
              <ul className={styles.list}>
                {c.blocks.map((b) => {
                  const look = blockLook(b.phase);
                  return (
                    <li key={b.block_id}>
                      <span className={styles.meta}>
                        <code>{b.source}</code>
                        <StatusText tone={look.tone} icon={look.icon}>
                          {look.label}
                        </StatusText>
                        <span className={styles.soft}>
                          {b.authorization === "policy" ? "by policy" : "by you"}
                          {b.assurance === "unverified" ? ", coverage unverified" : ""} ·{" "}
                          <Time at={b.created_at} />
                        </span>
                        <Link
                          className={styles.inlineLink}
                          to={`/operations/${b.operation_id}?step=${b.step_id}`}
                        >
                          Open its operation
                        </Link>
                      </span>
                    </li>
                  );
                })}
              </ul>
            )}
          </>
        )}
      </Panel>
    </section>
  );
}

/** The Safety tab. */
export function SafetyTab({ name, connected }: { name: string; connected: boolean }) {
  return (
    <div className={styles.tabBody}>
      <HelperPanel name={name} connected={connected} />
      <Paths name={name} />
      <Containment name={name} />
    </div>
  );
}
