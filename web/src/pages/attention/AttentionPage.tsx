/** Everything that waits for the owner, grouped by urgency. Rows only navigate; nothing is approved here. */
import { useId, useState } from "react";
import { Link } from "react-router";
import { Button, SectionHeading } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { AttentionRow, RowList } from "./AttentionRow";
import { countWord } from "./format";
import { ATTENTION_ORDER, HOME_KINDS, KIND, type AttentionKind } from "./tone";
import { useAttention } from "./useAttention";
import { useNow } from "./useNow";
import styles from "./AttentionPage.module.css";

const ALL = "all";

/** The Attention page. */
export function AttentionPage() {
  const attention = useAttention();
  const now = useNow();
  const [host, setHost] = useState(ALL);
  const [kind, setKind] = useState<AttentionKind | typeof ALL>(ALL);
  const hostId = useId();
  const kindId = useId();

  if (attention.isLoading) {
    return <Loading label="Gathering what needs you" />;
  }
  if (attention.error) {
    return <LoadError error={attention.error} onRetry={attention.retry} />;
  }

  const items = attention.items;
  const hosts = [...new Set(items.map((item) => item.host).filter((h): h is string => !!h))].sort();
  const shown = items.filter(
    (item) => (host === ALL || item.host === host) && (kind === ALL || item.kind === kind),
  );
  const count = items.length;
  const heading =
    count === 0
      ? "Nothing needs you."
      : `${countWord(count)} ${count === 1 ? "thing waits" : "things wait"} for you.`;

  return (
    <div className={styles.page}>
      <header className={styles.head}>
        <h1 className={styles.sentence}>{heading}</h1>
        {count > 0 && (
          <p className={styles.quiet}>Most urgent first, newest first in each group.</p>
        )}
      </header>

      {count === 0 ? (
        <EmptyState>
          The house is quiet.{" "}
          <Link className={styles.link} to="/">
            Back to Home
          </Link>
        </EmptyState>
      ) : (
        <>
          <div className={styles.filters} role="group" aria-label="Filters">
            <label htmlFor={hostId}>Host</label>
            <select id={hostId} value={host} onChange={(event) => setHost(event.target.value)}>
              <option value={ALL}>All hosts</option>
              {hosts.map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
            <label htmlFor={kindId}>Kind</label>
            <select
              id={kindId}
              value={kind}
              onChange={(event) => setKind(event.target.value as AttentionKind | typeof ALL)}
            >
              <option value={ALL}>Everything</option>
              {ATTENTION_ORDER.map((value) => (
                <option key={value} value={value}>
                  {KIND[value].group}
                </option>
              ))}
            </select>
          </div>

          {shown.length === 0 && (
            <EmptyState>
              Nothing matches these filters.{" "}
              <Button
                variant="link"
                onClick={() => {
                  setHost(ALL);
                  setKind(ALL);
                }}
              >
                Show everything
              </Button>
            </EmptyState>
          )}

          {ATTENTION_ORDER.map((group) => {
            const rows = shown.filter((item) => item.kind === group);
            if (rows.length === 0) return null;
            const id = `attention-${group}`;
            return (
              <section key={group} aria-labelledby={id}>
                <SectionHeading id={id} note={`${rows.length}`}>
                  {KIND[group].group}
                </SectionHeading>
                <RowList level={HOME_KINDS.has(group) ? 2 : 1} label={KIND[group].group}>
                  {rows.map((item) => (
                    <AttentionRow key={item.key} item={item} now={now} />
                  ))}
                </RowList>
              </section>
            );
          })}
        </>
      )}
    </div>
  );
}
