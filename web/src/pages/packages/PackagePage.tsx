/**
 * One imported package: who signed it, the hosts that have it with the switch for its skills on
 * each, its jobs, and the signature file as imported.
 */
import { useParams } from "react-router";
import type { Schemas } from "../../api/client";
import { CopyButton } from "../../ui/CopyButton";
import { Panel, SectionHeading, Tag } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { Time } from "../incidents/Time";
import { useHostList } from "../hosts/queries";
import { CopyRow } from "./HostCopies";
import { JobTable } from "./JobTable";
import { PackageHeader } from "./PackageHeader";
import { useHostPackages, useJobs, usePackage, usePackagesStatus } from "./queries";
import { copyLook } from "./tone";
import styles from "./Packages.module.css";

type Seen = Schemas["PackageHostDto"];

/** One host that has the package: its full copy (with the switch) once its list is read. */
function HostRow({
  seen,
  name,
  version,
  packagesOn,
}: {
  seen: Seen;
  name: string;
  version: string;
  packagesOn: boolean;
}) {
  const copies = useHostPackages(seen.host_name);
  const hosts = useHostList();
  const connected = hosts.data?.find((h) => h.id === seen.host_id)?.connected ?? false;
  const copy = copies.data?.entries.find((c) => c.name === name && c.version === version);
  if (copy) {
    return (
      <CopyRow
        host={seen.host_name}
        copy={copy}
        packagesOn={packagesOn}
        connected={connected}
        title="host"
      />
    );
  }
  const look = copyLook(seen.status);
  return (
    <li className={styles.copy} data-tone={look.tone}>
      <div className={styles.copyText}>
        <span className={styles.copyTitle}>{seen.host_name}</span>
        <span className={styles.tags}>
          <Tag tone={look.tone} icon={look.icon}>
            {look.label}
          </Tag>
        </span>
        <span className={styles.soft}>
          Seen <Time at={seen.observed_at} />
        </span>
      </div>
    </li>
  );
}

/** The package page. */
export function PackagePage() {
  const { name = "", version = "" } = useParams();
  const pkg = usePackage(name, version);
  const status = usePackagesStatus();
  const active = useJobs("active", { name });
  const finished = useJobs("finished", { name });
  const on = status.data?.enabled ?? false;

  // Drawn once the jobs are read too, so the sections under them never jump into place.
  if (pkg.isPending || active.isPending || finished.isPending) {
    return <Loading label="Loading the package" />;
  }
  if (pkg.isError) return <LoadError error={pkg.error} onRetry={() => void pkg.refetch()} />;
  const p = pkg.data;
  const jobs = [...(active.data?.items ?? []), ...(finished.data?.items ?? [])].filter(
    (j) => j.version === version,
  );

  return (
    <div className={styles.detail}>
      <PackageHeader pkg={p} packagesOn={on} />

      <section aria-labelledby="hosts-title" className={styles.section}>
        <SectionHeading id="hosts-title" note="installing never switches skills on">
          On hosts
        </SectionHeading>
        <Panel className={styles.card}>
          {p.hosts.length === 0 ? (
            <EmptyState>No host has this version yet.</EmptyState>
          ) : (
            <ul className={styles.copies}>
              {p.hosts.map((h) => (
                <HostRow key={h.host_id} seen={h} name={name} version={version} packagesOn={on} />
              ))}
            </ul>
          )}
        </Panel>
      </section>

      <section aria-labelledby="jobs-title" className={styles.section}>
        <SectionHeading id="jobs-title">Jobs</SectionHeading>
        {active.isPending || finished.isPending ? (
          <Loading label="Loading jobs" delay={300} />
        ) : jobs.length === 0 ? (
          <Panel className={styles.card}>
            <EmptyState>No install or uninstall of this version yet.</EmptyState>
          </Panel>
        ) : (
          <JobTable jobs={jobs} label="Jobs for this package" />
        )}
      </section>

      <section aria-labelledby="sig-title" className={styles.section}>
        <SectionHeading id="sig-title" note="as imported">
          Signature
        </SectionHeading>
        <Panel className={styles.card}>
          <div className={styles.cardBar}>
            <span className={styles.soft}>Each host checks it again against its own keys.</span>
            <CopyButton text={p.signature_toml} label="Copy the signature" />
          </div>
          <pre className={styles.pre}>{p.signature_toml}</pre>
        </Panel>
      </section>
    </div>
  );
}
