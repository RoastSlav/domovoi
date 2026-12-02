/**
 * What is installed where, at the top of Packages: every host's copies as the hub last saw them,
 * each with its state, whether its skills run, and the switch for them. With a host chosen it
 * shows that host only. "Check" asks the agents to list what is really there (the step to take
 * after an outcome nobody knows).
 */
import { useQueries } from "@tanstack/react-query";
import { useState } from "react";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";
import { Button, Panel, SectionHeading } from "../../ui/kit";
import { EmptyState, LoadError, Loading, describeError } from "../../ui/states";
import { Icon } from "../../ui/icons";
import { Collapse } from "../../ui/Collapse";
import { CopyRow } from "./HostCopies";
import { usePackageCommands } from "./queries";
import styles from "./Packages.module.css";

type Host = Schemas["HostDto"];

/** One installed copy with the host it is on. */
export type Placed = { host: Host; copy: Schemas["HostPackageDto"] };

/** Every copy on `hosts`, read through the same queries as a host's own list. */
export function useInstalled(hosts: Host[]) {
  const results = useQueries({
    queries: hosts.map((h) => ({
      queryKey: [...keys.packages, "host", h.name],
      queryFn: () =>
        unwrap(api.GET("/api/v1/hosts/{name}/packages", { params: { path: { name: h.name } } })),
    })),
  });
  const placed: Placed[] = [];
  results.forEach((r, i) => {
    for (const copy of r.data?.entries ?? []) placed.push({ host: hosts[i]!, copy });
  });
  placed.sort(
    (a, b) =>
      a.copy.name.localeCompare(b.copy.name) ||
      b.copy.version.localeCompare(a.copy.version) ||
      a.host.name.localeCompare(b.host.name),
  );
  return {
    placed,
    pending: results.some((r) => r.isPending),
    error: results.find((r) => r.isError)?.error ?? null,
    retry: () => results.forEach((r) => r.isError && void r.refetch()),
  };
}

/** The Installed section. `hosts` is every enrolled host, or the one chosen in the filter. */
export function Installed({ hosts, packagesOn }: { hosts: Host[]; packagesOn: boolean }) {
  const installed = useInstalled(hosts);
  const { refresh } = usePackageCommands();
  const [checking, setChecking] = useState(false);
  const [outcome, setOutcome] = useState<{ ok: boolean; text: string } | null>(null);
  const online = hosts.filter((h) => h.connected);
  const one = hosts.length === 1 ? hosts[0] : null;

  const check = async () => {
    setChecking(true);
    setOutcome(null);
    const done = await Promise.allSettled(online.map((h) => refresh.mutateAsync(h.name)));
    const failed = done.find((d) => d.status === "rejected");
    setOutcome(
      failed
        ? { ok: false, text: describeError((failed as PromiseRejectedResult).reason) }
        : {
            ok: true,
            text: one
              ? "The host listed what it has installed."
              : "Every online host listed what it has installed.",
          },
    );
    setChecking(false);
  };
  const blocked = !packagesOn
    ? "Packages are switched off on this hub (Settings)."
    : online.length === 0
      ? one
        ? "The host is offline."
        : "No host is online."
      : checking
        ? "Asking…"
        : undefined;

  return (
    <section aria-labelledby="installed-title" className={styles.section}>
      <SectionHeading id="installed-title" note="installing never switches skills on">
        {one ? `Installed on ${one.name}` : "Installed"}
      </SectionHeading>
      <Panel className={styles.card}>
        <div className={styles.cardBar}>
          <span className={styles.soft}>
            As the hub last saw it. Each run of a skill still needs its own approval.
          </span>
          <Button icon="refresh" onClick={() => void check()} disabledReason={blocked}>
            {one ? "Check the host" : "Check every host"}
          </Button>
        </div>
        <Collapse open={outcome !== null}>
          {outcome && (
            <p
              className={outcome.ok ? styles.good : styles.bad}
              role={outcome.ok ? "status" : "alert"}
            >
              <Icon name={outcome.ok ? "ok" : "alert"} draw={outcome.ok} />
              {outcome.text}
            </p>
          )}
        </Collapse>
        {installed.pending ? (
          <Loading label="Reading what is installed" delay={300} />
        ) : installed.error ? (
          <LoadError error={installed.error} onRetry={installed.retry} />
        ) : installed.placed.length === 0 ? (
          <EmptyState>
            {one
              ? `No packages are installed on ${one.name}.`
              : "Nothing is installed yet. Open a package below to install it on hosts."}
          </EmptyState>
        ) : (
          <ul className={styles.copies}>
            {installed.placed.map(({ host, copy }) => (
              <CopyRow
                key={`${host.id}:${copy.name}@${copy.version}`}
                host={host.name}
                copy={copy}
                packagesOn={packagesOn}
                connected={host.connected}
                title={one ? "package" : "both"}
              />
            ))}
          </ul>
        )}
      </Panel>
    </section>
  );
}
