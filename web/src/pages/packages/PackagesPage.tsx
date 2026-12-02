/**
 * Packages: running install jobs first, then what is installed on each host with its skills
 * switch, the imported packages with the store's room, and finished jobs. A host (`?host=`) or a
 * name (`?q=`) narrows every section. Every read works with packages switched off; the page then
 * says where to switch them on.
 */
import { useState } from "react";
import { Link, useSearchParams } from "react-router";
import { Collapse } from "../../ui/Collapse";
import { SearchField, Select } from "../../ui/fields";
import { Icon } from "../../ui/icons";
import { Button, Panel, SectionHeading } from "../../ui/kit";
import { Loading } from "../../ui/states";
import { useHostList } from "../hosts/queries";
import { Installed, useInstalled } from "./Installed";
import { ImportForm } from "./ImportForm";
import { JobTable } from "./JobTable";
import { FinishedJobs } from "./FinishedJobs";
import { useJobs, usePackagesStatus } from "./queries";
import { StoreSection } from "./StoreSection";
import list from "../../ui/listPage.module.css";
import styles from "./Packages.module.css";

/** The Packages page. */
export function PackagesPage() {
  const [params, setParams] = useSearchParams();
  const hostName = params.get("host") ?? "";
  const query = params.get("q") ?? "";
  const hosts = useHostList();
  const host = hosts.data?.find((h) => h.name === hostName);
  const filter = { hostId: host?.id };
  const ready = !hostName || Boolean(host);
  const unknownHost = Boolean(hostName) && hosts.isSuccess && !host;
  const status = usePackagesStatus();
  const active = useJobs("active", filter);
  const finished = useJobs("finished", filter);
  const [importing, setImporting] = useState(false);
  const on = status.data?.enabled ?? false;
  const enrolled = (hosts.data ?? []).filter((h) => h.agent_enrolled);
  // Read across every host, so each stored package can say where it is installed.
  const installed = useInstalled(enrolled);

  const update = (key: string, value: string) => {
    const next = new URLSearchParams(params);
    if (value) next.set(key, value);
    else next.delete(key);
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
          <SearchField
            label="Find a package"
            value={query}
            placeholder="Find a package"
            onChange={(value) => update("q", value)}
          />
          <Select
            label="Host"
            value={hostName}
            onChange={(value) => update("host", value)}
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

      {hosts.data ? (
        <Installed hosts={host ? [host] : enrolled} packagesOn={on} query={query} />
      ) : (
        <Loading label="Loading hosts" delay={300} />
      )}

      <StoreSection
        status={status.data}
        placed={installed.placed}
        query={query}
        canImport={on}
        onImport={() => setImporting(true)}
      />

      <FinishedJobs
        jobs={done}
        pending={finished.isPending || (!ready && !unknownHost)}
        error={finished.isError ? finished.error : null}
        onRetry={() => void finished.refetch()}
        hostName={host?.name ?? null}
        query={query}
      />
    </section>
  );
}
