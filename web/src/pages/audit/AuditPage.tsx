/**
 * Audit: everything you and Domovoi changed, in the order it happened, as evidence. Whether the
 * record is unchanged sits above it; filters (words, who, area, host, when) sit in the address so
 * a view can be linked; each entry opens in place to its full detail. Nothing here writes.
 */
import { useCallback, useMemo } from "react";
import { useSearchParams } from "react-router";
import { Button, Panel } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { useHosts } from "../attention/data";
import { hostIcon } from "../hosts/tone";
import { AuditFilters } from "./AuditFilters";
import { AuditList } from "./AuditList";
import type { HostNames } from "./AuditRow";
import { IntegrityStrip } from "./IntegrityStrip";
import { useSwap } from "./swap";
import {
  filtered,
  filterFrom,
  NO_FILTER,
  paramsFor,
  useAuditLog,
  type AuditFilter,
} from "./queries";
import list from "../../ui/listPage.module.css";
import styles from "./Audit.module.css";

/** The Audit page. */
export function AuditPage() {
  const [params, setParams] = useSearchParams();
  const filter = useMemo(() => filterFrom(params), [params]);
  const hosts = useHosts();
  const names: HostNames = useMemo(
    () => new Map((hosts.data ?? []).map((h) => [h.id, { name: h.name, icon: hostIcon(h) }])),
    [hosts.data],
  );
  // The address names a host; the hub filters by its id. An unknown name matches nothing.
  const hostId = filter.host ? (hosts.data?.find((h) => h.name === filter.host)?.id ?? null) : "";
  const log = useAuditLog({ ...filter, host: hostId ?? "" });
  const waitingForHost = filter.host !== "" && !hosts.data;
  const unknownHost = filter.host !== "" && hosts.isSuccess && hostId === null;

  const change = useCallback(
    (next: AuditFilter) => setParams(paramsFor(next), { replace: true }),
    [setParams],
  );
  const any = filtered(filter);
  // What the hub answered for this filter, as one value: it changes only when the answer does.
  const answer = useMemo(
    () =>
      log.data
        ? {
            pages: log.data.pages.map((p) => p.items),
            unknownHost,
            any,
            host: filter.host,
          }
        : undefined,
    [log.data, unknownHost, any, filter.host],
  );
  const key = JSON.stringify({ ...filter, q: filter.q.trim(), hostId });
  const ready = Boolean(log.data) && !log.isPlaceholderData && !waitingForHost;
  const { shown, box } = useSwap(key, answer, ready);
  const view = shown?.value;
  const empty = view ? view.pages.every((p) => p.length === 0) : false;

  return (
    <section className={`${list.page} ${styles.page}`} aria-labelledby="audit-title">
      <h1 id="audit-title" className="visually-hidden">
        Audit
      </h1>
      <IntegrityStrip />
      <header className={list.head}>
        <AuditFilters filter={filter} hosts={hosts.data ?? []} onChange={change} />
      </header>

      {log.isError && !view ? (
        <LoadError error={log.error} onRetry={() => void log.refetch()} />
      ) : !shown || !view ? (
        <Loading label="Reading the record" delay={300} />
      ) : (
        <div
          ref={box}
          className={styles.swap}
          data-stale={!ready || undefined}
          aria-busy={!ready || undefined}
        >
          {view.unknownHost || empty ? (
            <Panel key={shown.key} className={styles.fadeIn}>
              <EmptyPanel
                title={view.any ? "Nothing matches" : "Nothing recorded yet"}
                action={
                  view.any ? (
                    <Button icon="close" onClick={() => change(NO_FILTER)}>
                      Clear filters
                    </Button>
                  ) : undefined
                }
              >
                {view.unknownHost
                  ? `No host is called ${view.host}.`
                  : view.any
                    ? "No entry fits every filter. Try fewer words, or a longer time."
                    : "Every change you or Domovoi make is written here: who, when, and what exactly."}
              </EmptyPanel>
            </Panel>
          ) : (
            <AuditList
              key={shown.key}
              pages={view.pages}
              hosts={names}
              filtered={view.any}
              hasMore={Boolean(log.hasNextPage)}
              older={{
                pending: log.isFetchingNextPage,
                error: log.isFetchNextPageError ? log.error : null,
              }}
              more={() => void log.fetchNextPage()}
            />
          )}
        </div>
      )}
    </section>
  );
}
