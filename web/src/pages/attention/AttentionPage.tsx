/** Everything that waits for the owner, grouped by urgency. Rows only navigate; nothing is approved here. */
import { useState } from "react";
import { Link, useSearchParams } from "react-router";
import { Select } from "../../ui/fields";
import { Button, Panel, SectionHeading } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { AttentionRow, RowList } from "./AttentionRow";
import { countWord } from "./format";
import { ATTENTION_ORDER, HOME_KINDS, KIND, type AttentionKind } from "./tone";
import { useAttention } from "./useAttention";
import { useNow } from "./useNow";
import { useHostList } from "../hosts/queries";
import styles from "./AttentionPage.module.css";
import { everyHost, namedHostOption } from "../hosts/options";

const ALL = "all";

/** The Attention page. */
export function AttentionPage() {
  const attention = useAttention();
  const now = useNow();
  const hostList = useHostList();
  const [host, setHost] = useState(ALL);
  // `?kind=advisory` (as the settings health strip links) opens on that kind.
  const [params] = useSearchParams();
  const asked = params.get("kind");
  const [kind, setKind] = useState<AttentionKind | typeof ALL>(
    () => ATTENTION_ORDER.find((k) => k === asked) ?? ALL,
  );
  // Set once the owner changes a filter; from then on results cross-fade instead of rising.
  const [filtered, setFiltered] = useState(false);

  if (attention.isLoading) {
    return <Loading label="Gathering what needs you" />;
  }
  if (attention.error) {
    return <LoadError error={attention.error} onRetry={attention.retry} />;
  }

  const items = attention.items;
  const hosts = [...new Set(items.map((item) => item.host).filter((h): h is string => !!h))].sort();
  // Only the kinds that wait (on the chosen host) are offered, so no choice leads to nothing;
  // the chosen kind stays listed even when a host change leaves it empty.
  const onHost = items.filter((item) => host === ALL || item.host === host);
  const kinds = ATTENTION_ORDER.filter(
    (value) => value === kind || onHost.some((item) => item.kind === value),
  );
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
        <Panel>
          <EmptyPanel
            title="The house is quiet"
            action={
              <Link className={styles.link} to="/">
                Back to Home
              </Link>
            }
          >
            Approvals, questions and anything that needs you will wait here.
          </EmptyPanel>
        </Panel>
      ) : (
        <>
          <div className={styles.filters} role="group" aria-label="Filters">
            <Select
              label="Host"
              value={host}
              onChange={(value) => {
                setFiltered(true);
                setHost(value);
              }}
              options={[
                everyHost(ALL, "All hosts"),
                ...hosts.map((name) => namedHostOption(name, hostList.data ?? [])),
              ]}
            />
            <Select<AttentionKind | typeof ALL>
              label="Kind"
              value={kind}
              onChange={(value) => {
                setFiltered(true);
                setKind(value);
              }}
              options={[
                { value: ALL, label: "Everything" },
                ...kinds.map((value) => ({
                  value,
                  label: `${KIND[value].group} (${onHost.filter((i) => i.kind === value).length})`,
                })),
              ]}
            />
          </div>

          {/* A filter change swaps the groups with one quick cross-fade; rows do not rise again. */}
          <div
            key={`${host}|${kind}`}
            className={styles.results}
            data-swapped={filtered || undefined}
          >
            {shown.length === 0 && (
              <Panel>
                <EmptyPanel
                  title="Nothing matches these filters"
                  action={
                    <Button
                      variant="link"
                      onClick={() => {
                        setHost(ALL);
                        setKind(ALL);
                      }}
                    >
                      Show everything
                    </Button>
                  }
                />
              </Panel>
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
          </div>
        </>
      )}
    </div>
  );
}
