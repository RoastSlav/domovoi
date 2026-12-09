/** The incident queue: what needs action first, then what is watched, expected or resolved. */
import { useDeferredValue } from "react";
import { Link, useSearchParams } from "react-router";
import { Icon } from "../../ui/icons";
import { Button, Panel } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { FirstScanFindings } from "./FirstScanFindings";
import { IncidentTable } from "./IncidentTable";
import { TABS, useHosts, useIncidentList, type TabId } from "./queries";
import { needsAction } from "./tone";
import { SearchField, Select } from "../../ui/fields";
import { useSlidingIndicator } from "../../ui/useSlidingIndicator";
import styles from "./IncidentsPage.module.css";
import { everyHost, hostOption } from "../hosts/options";

function tabFrom(value: string | null): TabId {
  return TABS.find((t) => t.id === value)?.id ?? "needs";
}

/** Lists incidents by group, with search and a host filter, newest first after what needs action. */
export function IncidentsPage() {
  const [params] = useSearchParams();
  const host = params.get("host") ?? "";
  // The review link in digests and first-scan messages lists one host's undecided findings.
  if (params.get("scan") === "first" && host) {
    return <FirstScanFindings host={host} />;
  }
  return <IncidentList />;
}

function IncidentList() {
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
  const tabsTrack = useSlidingIndicator<HTMLElement>('[aria-current="page"]', tab);

  return (
    <section className={styles.page} aria-labelledby="incidents-title">
      <header className={styles.head}>
        <h1 id="incidents-title" className="visually-hidden">
          Incidents
        </h1>
        <nav ref={tabsTrack} aria-label="Incident groups" className={styles.tabs}>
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
        <div className={styles.filters} role="search">
          <SearchField
            label="Search incidents"
            value={q}
            placeholder="Search title, check or target"
            onChange={(value) => update("q", value)}
          />
          <Select
            label="Host"
            value={host}
            onChange={(value) => update("host", value)}
            options={[everyHost(""), ...(hosts.data ?? []).map((h) => hostOption(h))]}
          />
        </div>
      </header>

      {/* While a new tab or filter loads, the current rows stay and dim; nothing collapses. */}
      <div
        className={styles.results}
        data-stale={list.isPlaceholderData || undefined}
        aria-busy={list.isFetching || undefined}
      >
        {list.isPending ? (
          <Loading label="Loading incidents" />
        ) : list.isError && !list.data ? (
          <LoadError error={list.error} onRetry={() => void list.refetch()} />
        ) : ordered.length === 0 ? (
          <Panel>
            {filtered ? (
              <EmptyPanel title="No incidents match this search">
                Try fewer words or another host.
              </EmptyPanel>
            ) : tab === "needs" ? (
              <EmptyPanel
                title="Nothing needs action"
                action={
                  <Link to={tabLink("watching")} replace className={styles.emptyLink}>
                    See what is being watched
                    <Icon name="chevron" />
                  </Link>
                }
              >
                When a check finds something you should look at, it shows up here.
              </EmptyPanel>
            ) : (
              <EmptyPanel title="Nothing here">
                No incidents are in this group right now.
              </EmptyPanel>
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
      </div>
    </section>
  );
}
