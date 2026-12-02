/**
 * What is installed where, near the top of Packages: one group per host with its packages and
 * their skills switches, as the hub last saw them. A chosen host shows that host only; a name
 * typed in the filter narrows every group.
 */
import { useQueries } from "@tanstack/react-query";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";
import { Panel, SectionHeading } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { InstalledHost } from "./InstalledHost";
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
  return {
    placed,
    pending: results.some((r) => r.isPending),
    error: results.find((r) => r.isError)?.error ?? null,
    retry: () => results.forEach((r) => r.isError && void r.refetch()),
  };
}

/** Whether a package name matches what was typed in the filter. */
export function matches(name: string, query: string): boolean {
  return name.toLowerCase().includes(query.trim().toLowerCase());
}

/** The Installed section. `hosts` is every enrolled host, or the one chosen in the filter. */
export function Installed({
  hosts,
  packagesOn,
  query,
}: {
  hosts: Host[];
  packagesOn: boolean;
  query: string;
}) {
  const installed = useInstalled(hosts);
  const one = hosts.length === 1 ? hosts[0] : null;
  const shown = installed.placed.filter((p) => matches(p.copy.name, query));
  const groups = hosts
    .map((host) => ({
      host,
      copies: shown.filter((p) => p.host.id === host.id).map((p) => p.copy),
    }))
    .filter((g) => g.copies.length > 0);
  const empty = hosts.filter((h) => !installed.placed.some((p) => p.host.id === h.id));

  return (
    <section aria-labelledby="installed-title" className={styles.section}>
      <SectionHeading
        id="installed-title"
        note="as the hub last saw it; each run of a skill still needs its own approval"
      >
        {one ? `Installed on ${one.name}` : "Installed"}
      </SectionHeading>
      <Panel className={styles.installed}>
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
        ) : groups.length === 0 ? (
          <EmptyState>No installed package matches “{query.trim()}”.</EmptyState>
        ) : (
          <>
            {groups.map((g) => (
              <InstalledHost
                key={g.host.id}
                host={g.host}
                copies={g.copies}
                packagesOn={packagesOn}
              />
            ))}
            {!one && empty.length > 0 && !query.trim() && (
              <p className={styles.emptyHosts}>
                Nothing installed on {empty.map((h) => h.name).join(", ")}.
              </p>
            )}
          </>
        )}
      </Panel>
    </section>
  );
}
