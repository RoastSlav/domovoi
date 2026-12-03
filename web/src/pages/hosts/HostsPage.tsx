/** Every host: what needs attention first, with Add host as the page's one main action. */
import { Link, useNavigate, useSearchParams } from "react-router";
import { Button, Panel } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { useSlidingIndicator } from "../../ui/useSlidingIndicator";
import { useNow } from "../attention/useNow";
import { HostTable } from "./HostTable";
import { useHostList } from "./queries";
import { hostState } from "./tone";
import styles from "../../ui/listPage.module.css";
import own from "./HostsPage.module.css";

const TABS = [
  { id: "all", label: "All" },
  { id: "attention", label: "Needs attention" },
  { id: "offline", label: "Offline" },
] as const;

type TabId = (typeof TABS)[number]["id"];

/** Lists hosts with a filter by state. */
export function HostsPage() {
  const [params] = useSearchParams();
  const tab: TabId = TABS.find((t) => t.id === params.get("tab"))?.id ?? "all";
  const list = useHostList();
  const navigate = useNavigate();
  const now = useNow();
  const tabsTrack = useSlidingIndicator<HTMLElement>('[aria-current="page"]', tab);

  const hosts = list.data ?? [];
  const shown = hosts.filter((h) =>
    tab === "offline"
      ? h.agent_enrolled && !h.connected
      : tab === "attention"
        ? hostState(h, { approvals: 0, critical: 0 }, now).problem
        : true,
  );

  return (
    <section className={styles.page} aria-labelledby="hosts-title">
      <header className={styles.head}>
        <h1 id="hosts-title" className="visually-hidden">
          Hosts
        </h1>
        <nav ref={tabsTrack} aria-label="Host groups" className={styles.tabs}>
          {TABS.map((t) => (
            <Link
              key={t.id}
              to={`?tab=${t.id}`}
              replace
              className={styles.tab}
              aria-current={t.id === tab ? "page" : undefined}
            >
              {t.label}
            </Link>
          ))}
        </nav>
        <div className={styles.filters}>
          <Button variant="primary" icon="hosts" onClick={() => navigate("/hosts/new")}>
            Add host
          </Button>
        </div>
      </header>

      <div className={styles.results}>
        {list.isPending ? (
          <Loading label="Loading hosts" />
        ) : list.isError && !list.data ? (
          <LoadError error={list.error} onRetry={() => void list.refetch()} />
        ) : hosts.length === 0 ? (
          <Panel>
            <EmptyPanel
              title="No hosts yet"
              action={
                <Button variant="primary" icon="hosts" onClick={() => navigate("/hosts/new")}>
                  Add your first host
                </Button>
              }
            >
              Add a machine and its agent starts reporting to this hub within a minute.
            </EmptyPanel>
          </Panel>
        ) : shown.length === 0 ? (
          <Panel>
            <EmptyPanel
              title={tab === "offline" ? "Every host is online" : "Nothing needs attention"}
            >
              <Link to="?tab=all" replace className={own.inlineLink}>
                See all hosts
              </Link>
            </EmptyPanel>
          </Panel>
        ) : (
          <HostTable hosts={shown} />
        )}
      </div>
    </section>
  );
}
