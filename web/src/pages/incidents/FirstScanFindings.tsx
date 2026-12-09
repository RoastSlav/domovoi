/** The findings of one host's first scan that still wait for a decision, as incident rows. */
import { Link } from "react-router";
import { useQuery } from "@tanstack/react-query";
import { api, unwrap } from "../../api/client";
import { keys } from "../../api/events";
import { Panel } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { IncidentTable } from "./IncidentTable";
import { useHosts } from "./queries";
import styles from "./IncidentsPage.module.css";

/** Lists the undecided first-scan findings of `host`, each opening its incident to decide on. */
export function FirstScanFindings({ host }: { host: string }) {
  const review = useQuery({
    queryKey: [...keys.incidents, "first-scan", host],
    queryFn: () =>
      unwrap(api.GET("/api/v1/hosts/{name}/first-scan", { params: { path: { name: host } } })),
  });
  const hosts = useHosts();
  const hostNames = new Map((hosts.data ?? []).map((h) => [h.id, h.name]));
  const waiting = (review.data?.groups ?? [])
    .flatMap((group) => group.findings)
    .filter((finding) => finding.waiting)
    .map((finding) => finding.incident);
  const every = `/incidents?${new URLSearchParams({ tab: "all", host }).toString()}`;

  return (
    <section className={styles.page} aria-labelledby="first-scan-title">
      <header className={styles.head}>
        <h1 id="first-scan-title" className={styles.scopeTitle}>
          First-scan findings on {host}
        </h1>
        <p className={styles.scope}>
          Open each one to decide whether it is a problem or expected.{" "}
          <Link to={every} className={styles.emptyLink}>
            Show every incident on {host}
          </Link>
        </p>
      </header>
      <div className={styles.results} aria-busy={review.isFetching || undefined}>
        {review.isPending ? (
          <Loading label="Loading first-scan findings" />
        ) : review.isError ? (
          <LoadError error={review.error} onRetry={() => void review.refetch()} />
        ) : waiting.length === 0 ? (
          <Panel>
            <EmptyPanel title="Nothing left to review">
              Every finding from this host&apos;s first scan has been decided.
            </EmptyPanel>
          </Panel>
        ) : (
          <IncidentTable items={waiting} hostNames={hostNames} />
        )}
      </div>
    </section>
  );
}
