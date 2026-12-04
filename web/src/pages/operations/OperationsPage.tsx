/** Every operation: what waits on the owner first, then what runs, then finished work. */
import { Link, useSearchParams } from "react-router";
import { Icon } from "../../ui/icons";
import { Button, Panel } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { Select } from "../../ui/fields";
import { useSlidingIndicator } from "../../ui/useSlidingIndicator";
import { useHosts } from "../incidents/queries";
import { OperationTable } from "./OperationTable";
import { TABS, useHostName, useOperationList, type TabId } from "./queries";
import styles from "../../ui/listPage.module.css";
import { everyHost, hostOption } from "../hosts/options";
import { byStatus } from "./order";

function tabFrom(value: string | null): TabId | null {
  return TABS.find((t) => t.id === value)?.id ?? null;
}

/** Lists operations by tab, with a host filter. */
export function OperationsPage() {
  const [params, setParams] = useSearchParams();
  const host = params.get("host") ?? "";
  const chosen = tabFrom(params.get("tab"));
  // With no tab chosen, open on what waits for the owner; when nothing does, on what runs.
  const waiting = useOperationList("you", host);
  const nothingWaits =
    waiting.isSuccess && waiting.data.pages.every((page) => page.items.length === 0);
  const tab: TabId = chosen ?? (nothingWaits ? "running" : "you");
  const list = useOperationList(tab, host);
  const hosts = useHosts();
  const hostName = useHostName();

  const update = (key: string, value: string) => {
    const next = new URLSearchParams(params);
    if (value) next.set(key, value);
    else next.delete(key);
    setParams(next, { replace: true });
  };
  const tabLink = (id: TabId) => {
    const next = new URLSearchParams(params);
    next.set("tab", id);
    return `?${next.toString()}`;
  };

  const items = byStatus((list.data?.pages ?? []).flatMap((page) => page.items));
  const filtered = Boolean(host);
  const tabsTrack = useSlidingIndicator<HTMLElement>('[aria-current="page"]', tab);

  return (
    <section className={styles.page} aria-labelledby="operations-title">
      <header className={styles.head}>
        <h1 id="operations-title" className="visually-hidden">
          Operations
        </h1>
        <nav ref={tabsTrack} aria-label="Operation groups" className={styles.tabs}>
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
          <Select
            label="Host"
            value={host}
            onChange={(value) => update("host", value)}
            options={[everyHost(""), ...(hosts.data ?? []).map((h) => hostOption(h))]}
          />
        </div>
      </header>

      <div
        className={styles.results}
        data-stale={list.isPlaceholderData || undefined}
        aria-busy={list.isFetching || undefined}
      >
        {list.isPending ? (
          <Loading label="Loading operations" />
        ) : list.isError && !list.data ? (
          <LoadError error={list.error} onRetry={() => void list.refetch()} />
        ) : items.length === 0 ? (
          <Panel>
            {filtered ? (
              <EmptyPanel title="No operations on this host">Try another host.</EmptyPanel>
            ) : tab === "you" ? (
              <EmptyPanel
                title="Nothing waits on you"
                action={
                  <Link to={tabLink("running")} replace className={styles.emptyLink}>
                    See what is running
                    <Icon name="chevron" />
                  </Link>
                }
              >
                When an operation needs your approval or an answer, it shows up here.
              </EmptyPanel>
            ) : tab === "running" ? (
              <EmptyPanel title="Nothing is running">
                Domovoi starts an operation when it investigates an incident or you ask it to do
                something.
              </EmptyPanel>
            ) : (
              <EmptyPanel title="Nothing here">No operations are in this group yet.</EmptyPanel>
            )}
          </Panel>
        ) : (
          <>
            <OperationTable items={items} hostName={hostName} />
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
