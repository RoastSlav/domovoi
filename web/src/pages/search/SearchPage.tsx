/**
 * Every result for a search, grouped by kind, with the kind and host to narrow it. The text, the
 * kind and the host live in the address (`/search?q=&kind=&host=`), so a search can be shared,
 * reloaded and stepped back through.
 */
import { useEffect, useMemo, useState } from "react";
import { Link, useSearchParams } from "react-router";
import { Select } from "../../ui/fields";
import { Icon } from "../../ui/icons";
import { Button, Kbd } from "../../ui/kit";
import { describeError, EmptyPanel, LoadError, Loading } from "../../ui/states";
import { useSlidingIndicator } from "../../ui/useSlidingIndicator";
import { useSwap } from "../audit/swap";
import { useHostList } from "../hosts/queries";
import { everyHost, hostOption } from "../hosts/options";
import { useAskOperator } from "../operator/ask";
import { KIND_LABEL, KINDS, type Kind } from "./hits";
import { Sewing } from "./HitRow";
import { useSearch, useSettled } from "./queries";
import { HitList, ResultGroups } from "./ResultGroups";
import { resultCount, startLists } from "./rows";
import styles from "./SearchPage.module.css";

function kindFrom(value: string | null): Kind | null {
  return (KINDS as readonly string[]).includes(value ?? "") ? (value as Kind) : null;
}

/** The search page. */
export function SearchPage() {
  const [params, setParams] = useSearchParams();
  const q = params.get("q") ?? "";
  const kind = kindFrom(params.get("kind"));
  const host = params.get("host") ?? "";
  const hosts = useHostList();
  const ask = useAskOperator();

  // The field leads; the address follows once typing pauses, and a new address (Back) refills it.
  const [text, setText] = useState(q);
  const [seenQ, setSeenQ] = useState(q);
  if (q !== seenQ) {
    setSeenQ(q);
    if (q !== text.trim()) setText(q);
  }
  const settled = useSettled(text, 160).trim();
  /** The address with `changes` applied; an empty value drops its key. */
  const link = (changes: Record<string, string>) => {
    const next = new URLSearchParams(params);
    for (const [k, v] of Object.entries(changes)) {
      if (v) next.set(k, v);
      else next.delete(k);
    }
    return `?${next.toString()}`;
  };
  const update = (changes: Record<string, string>) => setParams(link(changes), { replace: true });
  useEffect(() => {
    if (settled !== q) update({ q: settled });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- follows the settled text only
  }, [settled]);

  const kinds = useMemo(() => (kind ? [kind] : undefined), [kind]);
  // Every kind's count comes from the overview; a chosen kind fetches its own full list.
  const overview = useSearch({ text: settled, limit: 5, host });
  const chosen = useSearch({ text: kind ? settled : "", limit: 50, host, kinds });
  const shownSearch = kind ? chosen : overview;
  const total = resultCount(overview.groups);

  const key = JSON.stringify({ q: settled, kind, host });
  const ready = !shownSearch.stale && !shownSearch.waiting;
  const { shown, box } = useSwap(key, shownSearch.groups, ready || !settled);

  const pills = overview.groups.map((g) => ({ kind: g.kind, total: g.total }));
  const track = useSlidingIndicator<HTMLElement>(
    '[aria-current="page"]',
    `${kind}:${pills.length}`,
  );

  return (
    <section className={styles.page} aria-labelledby="search-title">
      <h1 id="search-title" className="visually-hidden">
        Search
      </h1>
      <div className={styles.bar} role="search">
        <label className={styles.field} data-search-field>
          <Icon name="search" size={20} />
          <span className="visually-hidden">Search everything</span>
          <input
            type="search"
            value={text}
            // A page opened to search starts in its field.
            autoFocus
            placeholder="Search hosts, incidents, notes, rules, settings…"
            onChange={(event) => setText(event.target.value)}
            spellCheck={false}
            autoComplete="off"
          />
          <Sewing shown={shownSearch.stale} />
          <Kbd>Ctrl K</Kbd>
        </label>
        <Select
          label="Host"
          hideLabel
          value={host}
          onChange={(value) => update({ host: value })}
          options={[everyHost(""), ...(hosts.data ?? []).map((h) => hostOption(h))]}
        />
      </div>

      {settled && pills.length > 0 && (
        <nav ref={track} aria-label="Kinds of result" className={styles.kinds}>
          <Link
            to={link({ kind: "" })}
            replace
            className={styles.kind}
            aria-current={kind === null ? "page" : undefined}
          >
            All <span className={styles.kindCount}>{total}</span>
          </Link>
          {pills.map((p) => (
            <Link
              key={p.kind}
              to={link({ kind: p.kind })}
              replace
              className={styles.kind}
              aria-current={kind === p.kind ? "page" : undefined}
            >
              {KIND_LABEL[p.kind]} <span className={styles.kindCount}>{p.total}</span>
            </Link>
          ))}
        </nav>
      )}

      {!settled ? (
        <StartPanel />
      ) : shownSearch.error && !shown ? (
        <LoadError error={shownSearch.error} onRetry={shownSearch.retry} />
      ) : !shown ? (
        <Loading label="Searching" delay={300} />
      ) : (
        <div ref={box} className={styles.swap} data-stale={!ready || undefined} aria-busy={!ready}>
          <div key={shown.key} className={styles.settle}>
            {shown.value.length > 0 ? (
              <ResultGroups groups={shown.value} kind={kind} showKind={(k) => link({ kind: k })} />
            ) : (
              <div className={styles.panel}>
                <EmptyPanel
                  title={`Nothing matches “${settled}”`}
                  action={
                    kind || host ? (
                      <Button icon="close" onClick={() => update({ kind: "", host: "" })}>
                        Search every kind and host
                      </Button>
                    ) : undefined
                  }
                >
                  Fewer or shorter words find more. The Operator can also look on your hosts.
                </EmptyPanel>
              </div>
            )}
            <button
              type="button"
              className={styles.ask}
              onClick={() => ask.mutate(settled)}
              disabled={ask.isPending}
            >
              <Icon name="operator" size={16} />
              <span>
                Ask the Operator: <b>{settled}</b>
              </span>
              <Icon name="chevron" size={14} />
            </button>
            {ask.isError && <p className={styles.error}>{describeError(ask.error)}</p>}
          </div>
        </div>
      )}
    </section>
  );
}

/** Before anything is typed: what was opened lately and where to go. */
function StartPanel() {
  const { recent, places } = useMemo(() => startLists(), []);
  const lists = [
    { label: "Recently opened", hits: recent },
    { label: "Go to", hits: places },
  ].filter((l) => l.hits.length > 0);
  return (
    <div className={styles.groups}>
      {lists.map((l) => (
        <section key={l.label} className={styles.group} aria-label={l.label}>
          <h2 className={styles.groupHead}>{l.label}</h2>
          <div className={styles.panel}>
            <HitList hits={l.hits} label={l.label} />
          </div>
        </section>
      ))}
    </div>
  );
}
