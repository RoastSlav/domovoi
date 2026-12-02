/**
 * Knowledge: what Domovoi knows and reads when it investigates. Three tabs: Facts (what needs
 * the owner, then facts and links by host), Notes (the owner's runbooks and reminders) and Past
 * work (finished operations). The tab, a host and words sit in the address, so a view can be
 * linked; the host and words narrow every tab.
 */
import { useState } from "react";
import { Link, useNavigate, useSearchParams } from "react-router";
import { Collapse } from "../../ui/Collapse";
import { SearchField, Select } from "../../ui/fields";
import { Icon } from "../../ui/icons";
import { Button, Panel } from "../../ui/kit";
import { Loading } from "../../ui/states";
import { useSlidingIndicator } from "../../ui/useSlidingIndicator";
import { useHostList } from "../hosts/queries";
import { FactsTab, type SourceFilter } from "./FactsTab";
import { ImportNotes } from "./ImportNotes";
import { newNotePath, NotesTab } from "./NotesTab";
import { PastTab } from "./PastTab";
import { useEntities } from "./queries";
import { Result } from "../incidents/Result";
import { StateForm } from "./StateForm";
import list from "../../ui/listPage.module.css";
import styles from "./Knowledge.module.css";

const TABS = [
  { id: "facts", label: "Facts", find: "Find a fact" },
  { id: "notes", label: "Notes", find: "Find a note" },
  { id: "past", label: "Past work", find: "Find past work" },
] as const;

type TabId = (typeof TABS)[number]["id"];

/** The Knowledge page. */
export function KnowledgePage() {
  const [params, setParams] = useSearchParams();
  const tab = TABS.find((t) => t.id === params.get("tab")) ?? TABS[0];
  const hostName = params.get("host") ?? "";
  const q = params.get("q") ?? "";
  const hosts = useHostList();
  const entities = useEntities();
  const host = hosts.data?.find((h) => h.name === hostName) ?? null;
  const [telling, setTelling] = useState(false);
  const [importing, setImporting] = useState(false);
  const [saved, setSaved] = useState<string | null>(null);
  const navigate = useNavigate();
  const track = useSlidingIndicator<HTMLElement>('[aria-current="page"]', tab.id);

  const update = (key: string, value: string) => {
    const next = new URLSearchParams(params);
    if (value) next.set(key, value);
    else next.delete(key);
    setParams(next, { replace: true });
  };
  const tabLink = (id: TabId) => {
    const next = new URLSearchParams(params);
    if (id === "facts") next.delete("tab");
    else next.set("tab", id);
    next.delete("from");
    next.delete("history");
    const s = next.toString();
    return s ? `?${s}` : "?";
  };

  return (
    <section className={`${list.page} ${styles.page}`} aria-labelledby="knowledge-title">
      <h1 id="knowledge-title" className="visually-hidden">
        Knowledge
      </h1>
      <header className={list.head}>
        <nav ref={track} aria-label="Knowledge sections" className={list.tabs}>
          {TABS.map((t) => (
            <Link
              key={t.id}
              to={tabLink(t.id)}
              replace
              className={list.tab}
              aria-current={t.id === tab.id ? "page" : undefined}
            >
              {t.label}
            </Link>
          ))}
        </nav>
        {/*
          Each tab's actions sit before the filters (after them on a phone), so the filters keep
          their place whichever tab has which actions.
        */}
        {tab.id === "facts" && (
          <div className={styles.headActions}>
            <Button
              variant="primary"
              icon="knowledge"
              aria-expanded={telling}
              onClick={() => setTelling(!telling)}
            >
              Tell Domovoi…
            </Button>
          </div>
        )}
        {tab.id === "notes" && (
          <div className={`${styles.actions} ${styles.headActions}`}>
            <Button
              icon="download"
              aria-expanded={importing}
              onClick={() => setImporting(!importing)}
            >
              Import .md files…
            </Button>
            <Button
              variant="primary"
              icon="note"
              onClick={() => void navigate(newNotePath(host?.name ?? null))}
            >
              New note
            </Button>
          </div>
        )}
        <div className={list.filters} role="search">
          <SearchField
            label={tab.find}
            value={q}
            placeholder={tab.find}
            onChange={(v) => update("q", v)}
          />
          <Select
            label="Host"
            value={hostName}
            onChange={(v) => update("host", v)}
            options={[
              { value: "", label: "Every host" },
              ...(hosts.data ?? []).map((h) => ({ value: h.name, label: h.name })),
            ]}
          />
        </div>
      </header>

      {hostName && hosts.isSuccess && !host && (
        <p className={styles.notice} role="note">
          <Icon name="info" />
          <span>No host is called {hostName}. Choose another host above.</span>
        </p>
      )}

      <div className={styles.openings}>
        <Collapse open={telling && tab.id === "facts" && hosts.isSuccess}>
          <div className={styles.opening}>
            <Panel className={styles.card}>
              {hosts.data && (
                <StateForm
                  hosts={hosts.data}
                  entities={entities.data ?? []}
                  hostId={host?.id}
                  onDone={() => setTelling(false)}
                  onSaved={setSaved}
                />
              )}
            </Panel>
          </div>
        </Collapse>
        <Collapse open={importing && tab.id === "notes" && hosts.isSuccess}>
          <div className={styles.opening}>
            <Panel className={styles.card}>
              {hosts.data && (
                <ImportNotes
                  hosts={hosts.data}
                  host={host?.name ?? ""}
                  onDone={() => setImporting(false)}
                />
              )}
            </Panel>
          </div>
        </Collapse>
        {/* What was just said stays in view where the form closed. */}
        <Result
          of={{ isSuccess: saved !== null && !telling, isError: false, error: null }}
          success={saved ?? ""}
        />
      </div>

      {!hosts.data ? (
        <Loading label="Loading hosts" delay={300} />
      ) : (
        <div key={tab.id} className={styles.swap}>
          {tab.id === "facts" && (
            <FactsTab
              hosts={hosts.data}
              host={host}
              q={q}
              source={(params.get("from") ?? "") as SourceFilter}
              history={params.get("history") === "1"}
              onSource={(s) => update("from", s)}
              onHistory={(h) => update("history", h ? "1" : "")}
            />
          )}
          {tab.id === "notes" && <NotesTab hosts={hosts.data} host={host} q={q} />}
          {tab.id === "past" && <PastTab host={host} q={q} />}
        </div>
      )}
    </section>
  );
}
