/** The incident queue: what needs action first, then what is watched, expected or resolved. */
import { useDeferredValue } from "react";
import { Link, useSearchParams } from "react-router";
import { Icon } from "../../ui/icons";
import { Button, Panel } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { IncidentTable } from "./IncidentTable";
import { TABS, useHosts, useIncidentList, type TabId } from "./queries";
import { needsAction } from "./tone";
import styles from "./IncidentsPage.module.css";

function tabFrom(value: string | null): TabId {
  return TABS.find((t) => t.id === value)?.id ?? "needs";
}

/** Lists incidents by group, with search and a host filter, newest first after what needs action. */
export function IncidentsPage() {
  const [params, setParams] = useSearchParams();
  const tab = tabFrom(params.get("tab"));
  const q = params.get("q") ?? "";
  const host = params.get("host") ?? "";
  const deferredQ = useDeferredValue(q);
  const list = useIncidentList(tab, deferredQ.trim(), host);
  const hosts = useHosts();

  const update = (key: string, value: string) => {
    const next = new URLSearchParams(params);
    if (value) {
      next.set(key, value);
    } else {
      next.delete(key);
    }
    setParams(next, { replace: true });
  };
  const tabLink = (id: TabId) => {
    const next = new URLSearchParams(params);
    next.set("tab", id);
    return `?${next.toString()}`;
  };

  const items = (list.data?.pages ?? []).flatMap((page) => page.items);
  const ordered = [...items].sort((a, b) => Number(needsAction(b)) - Number(needsAction(a)));
  const hostNames = new Map((hosts.data ?? []).map((h) => [h.id, h.name]));
  const filtered = Boolean(q || host);

  return (
    <section className={styles.page} aria-labelledby="incidents-title">
      <header className={styles.head}>
        <h1 id="incidents-title">Incidents</h1>
        <nav aria-label="Incident groups" className={styles.tabs}>
          {TABS.map((t) => (
            <Link
              key={t.id}
              to={tabLink(t.id)}
              replace
              className={styles.tab}
              aria-current={t.id === tab ? "page" : undefined}
            >
              {t.label}
            </Link>
          ))}
        </nav>
      </header>

      <div className={styles.filters} role="search">
        <label className={styles.search}>
          <Icon name="search" />
          <span className="visually-hidden">Search incidents</span>
          <input
            type="search"
            value={q}
            placeholder="Search title, check or target"
            onChange={(e) => update("q", e.target.value)}
          />
        </label>
        <label className={styles.hostFilter}>
          <span>Host</span>
          <select value={host} onChange={(e) => update("host", e.target.value)}>
            <option value="">Every host</option>
            {(hosts.data ?? []).map((h) => (
              <option key={h.id} value={h.name}>
                {h.name}
              </option>
            ))}
          </select>
        </label>
      </div>

      {list.isPending ? (
        <Loading label="Loading incidents" />
      ) : list.isError && !list.data ? (
        <LoadError error={list.error} onRetry={() => void list.refetch()} />
      ) : ordered.length === 0 ? (
        <Panel className={styles.empty}>
          {filtered ? (
            <EmptyState>No incidents match this search.</EmptyState>
          ) : tab === "needs" ? (
            <>
              <EmptyState>Nothing needs action.</EmptyState>
              <Link to={tabLink("watching")} replace className={styles.emptyLink}>
                See what is being watched
                <Icon name="chevron" />
              </Link>
            </>
          ) : (
            <EmptyState>No incidents in this group.</EmptyState>
          )}
        </Panel>
      ) : (
        <>
          <IncidentTable items={ordered} hostNames={hostNames} />
          {list.hasNextPage && (
            <div className={styles.more}>
              <Button
                onClick={() => void list.fetchNextPage()}
                disabledReason={list.isFetchingNextPage ? "Loading the next page." : undefined}
              >
                {list.isFetchingNextPage ? "Loading…" : "Load more"}
              </Button>
            </div>
          )}
          {list.isFetchNextPageError && (
            <LoadError error={list.error} onRetry={() => void list.fetchNextPage()} />
          )}
        </>
      )}
    </section>
  );
}
