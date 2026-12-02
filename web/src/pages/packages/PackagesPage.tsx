/**
 * Packages: running install jobs first, then what one host has installed (with `?host=`), the
 * imported packages with the store's room, and finished jobs. Every read works with packages
 * switched off; the page then says where to switch them on.
 */
import { useState } from "react";
import { Link, useSearchParams } from "react-router";
import { Collapse } from "../../ui/Collapse";
import { Select } from "../../ui/fields";
import { Icon } from "../../ui/icons";
import { Button, Panel, SectionHeading } from "../../ui/kit";
import { EmptyPanel, EmptyState, LoadError, Loading } from "../../ui/states";
import { useHostList } from "../hosts/queries";
import { Installed, useInstalled } from "./Installed";
import { ImportForm } from "./ImportForm";
import { JobTable } from "./JobTable";
import { PackageTable } from "./PackageTable";
import { useJobs, usePackages, usePackagesStatus } from "./queries";
import { StoreLine } from "./StoreLine";
import list from "../../ui/listPage.module.css";
import styles from "./Packages.module.css";

/** The Packages page. */
export function PackagesPage() {
  const [params, setParams] = useSearchParams();
  const hostName = params.get("host") ?? "";
  const hosts = useHostList();
  const host = hosts.data?.find((h) => h.name === hostName);
  const filter = { hostId: host?.id };
  const ready = !hostName || Boolean(host);
  const unknownHost = Boolean(hostName) && hosts.isSuccess && !host;
  const status = usePackagesStatus();
  const packages = usePackages();
  const active = useJobs("active", filter);
  const finished = useJobs("finished", filter);
  const [importing, setImporting] = useState(false);
  const on = status.data?.enabled ?? false;
  const enrolled = (hosts.data ?? []).filter((h) => h.agent_enrolled);
  // Read across every host, so each stored package can say where it is installed.
  const installed = useInstalled(enrolled);

  const pickHost = (value: string) => {
    const next = new URLSearchParams(params);
    if (value) next.set("host", value);
    else next.delete("host");
    setParams(next, { replace: true });
  };

  const running = ready ? (active.data?.items ?? []) : [];
  const done = ready ? (finished.data?.items ?? []) : [];

  return (
    <section className={`${list.page} ${styles.packagesPage}`} aria-labelledby="packages-title">
      <header className={list.head}>
        <h1 id="packages-title" className="visually-hidden">
          Packages
        </h1>
        <Button
          variant="primary"
          icon="download"
          aria-expanded={importing}
          onClick={() => setImporting(!importing)}
          disabledReason={
            status.isPending
              ? "Reading whether packages are on…"
              : !on
                ? "Packages are switched off on this hub (Settings)."
                : undefined
          }
        >
          Import a package…
        </Button>
        <div className={list.filters} role="search">
          <Select
            label="Host"
            value={hostName}
            onChange={pickHost}
            options={[
              { value: "", label: "Every host" },
              ...(hosts.data ?? []).map((h) => ({ value: h.name, label: h.name })),
            ]}
          />
        </div>
      </header>

      {unknownHost && (
        <p className={styles.offNotice} role="note">
          <Icon name="info" />
          <span>No host is called {hostName}. Choose another host above.</span>
        </p>
      )}

      {status.data && !status.data.enabled && (
        <p className={styles.offNotice} role="note">
          <Icon name="info" />
          <span>
            Packages are switched off on this hub. What is imported and installed stays readable;
            importing, installing and switching skills wait until they are on in{" "}
            <Link className={styles.inlineLink} to="/settings">
              Settings
            </Link>
            .
          </span>
        </p>
      )}

      {/* What opens here carries its own space below, so closed it adds no gap to the page. */}
      <div className={styles.openings}>
        <Collapse open={importing && on}>
          <div className={styles.opening}>
            <Panel className={styles.card}>
              <ImportForm
                onDone={() => setImporting(false)}
                maxBytes={status.data?.max_artifact_bytes ?? Infinity}
              />
            </Panel>
          </div>
        </Collapse>
        <Collapse open={running.length > 0}>
          <section
            aria-labelledby="running-title"
            className={`${styles.section} ${styles.opening}`}
          >
            <SectionHeading id="running-title" note="refreshes while a host is working">
              Running
            </SectionHeading>
            <JobTable jobs={running} label="Running jobs" />
          </section>
        </Collapse>
      </div>

      {hosts.data && <Installed hosts={host ? [host] : enrolled} packagesOn={on} />}

      <section aria-labelledby="store-title" className={styles.section}>
        <SectionHeading id="store-title" note="the hub checked each signature">
          Imported packages
        </SectionHeading>
        {status.data && <StoreLine status={status.data} />}
        {packages.isPending ? (
          <Loading label="Loading packages" />
        ) : packages.isError ? (
          <LoadError error={packages.error} onRetry={() => void packages.refetch()} />
        ) : packages.data.length === 0 ? (
          <Panel>
            <EmptyPanel
              title="No packages yet"
              action={
                on ? (
                  <Button icon="download" onClick={() => setImporting(true)}>
                    Import the first one
                  </Button>
                ) : undefined
              }
            >
              A package is a signed archive of skills. Import it here, then install it on hosts.
            </EmptyPanel>
          </Panel>
        ) : (
          <PackageTable items={packages.data} placed={installed.placed} />
        )}
      </section>

      <section aria-labelledby="finished-title" className={styles.section}>
        <SectionHeading id="finished-title" note="the latest 20">
          Finished jobs
        </SectionHeading>
        {finished.isPending || (!ready && !unknownHost) ? (
          <Loading label="Loading jobs" delay={300} />
        ) : finished.isError ? (
          <LoadError error={finished.error} onRetry={() => void finished.refetch()} />
        ) : done.length === 0 ? (
          <Panel className={styles.card}>
            <EmptyState>
              {host ? `No finished jobs on ${host.name}.` : "No install has finished yet."}
            </EmptyState>
          </Panel>
        ) : (
          <JobTable jobs={done} label="Finished jobs" />
        )}
      </section>
    </section>
  );
}
