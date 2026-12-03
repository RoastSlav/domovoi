/**
 * Whether the audit log is as it was written, above the list so it is never hidden. Each entry
 * carries the hash of the one before; the hub checks the newest 10,000 on every read here, and
 * "Check everything" walks back to the anchor. A break names the first entry that does not match.
 */
import { Button, Panel, Tag } from "../../ui/kit";
import { PopOnChange } from "../../ui/PopOnChange";
import { describeError, LoadError } from "../../ui/states";
import { relative } from "../incidents/Time";
import { useFullCheck, useRecentCheck } from "./queries";
import styles from "./Audit.module.css";

type Check = NonNullable<ReturnType<typeof useRecentCheck>["data"]>;

const count = (n: number) => n.toLocaleString("en-GB");

function words(check: Check): string {
  const c = check.chained;
  const when = relative(check.checked_at);
  if (c.status === "empty") return "Nothing has been recorded yet.";
  if (c.status === "broken") {
    const why = c.break_text ? ` (${c.break_text})` : "";
    return `Entry #${c.first_broken_seq ?? "?"} does not match what was written${why}. It and the entries after it may have been changed outside Domovoi.`;
  }
  const checked = c.checked ?? 0;
  return check.scope === "full"
    ? `All ${count(checked)} entries since the start chain back unchanged · checked ${when}.`
    : `The newest ${count(checked)} entries chain back unchanged · checked ${when}.`;
}

/** The strip. */
export function IntegrityStrip() {
  const recent = useRecentCheck();
  const full = useFullCheck();

  if (recent.isError)
    return <LoadError error={recent.error} onRetry={() => void recent.refetch()} />;
  if (!recent.data)
    return (
      <Panel className={styles.strip} aria-busy="true">
        <div className={styles.stripLine} />
      </Panel>
    );

  // A full check, once run, is the fuller answer until the next routine read is newer.
  const check =
    full.data && Date.parse(full.data.checked_at) >= Date.parse(recent.data.checked_at)
      ? full.data
      : recent.data;
  const status = check.chained.status;
  const broken = status === "broken";
  const tone = broken ? "red" : status === "intact" ? "sage" : undefined;
  const everything = check.scope === "full" && !broken;

  return (
    <Panel
      level={broken ? 2 : 1}
      className={styles.strip}
      aria-label="Whether the log is unchanged"
    >
      <div className={styles.stripLine} data-tone={tone}>
        <PopOnChange value={status}>
          {broken ? (
            <Tag tone="red" icon="alert">
              Changed
            </Tag>
          ) : status === "intact" ? (
            <Tag tone="sage" icon="verified">
              Unchanged
            </Tag>
          ) : (
            <Tag tone="soft" icon="audit">
              Empty
            </Tag>
          )}
        </PopOnChange>
        <span className={styles.stripText} role="status">
          {/* A new answer (a full check, a break) fades in; a routine re-read does not. */}
          <span
            key={`${check.scope}:${status}:${check.chained.checked ?? 0}`}
            className={styles.fadeIn}
          >
            {words(check)}
          </span>
          {full.isError && (
            <span className={styles.stripError}>
              {" "}
              The full check failed: {describeError(full.error)}
            </span>
          )}
        </span>
        <span className={styles.stripAction}>
          {status !== "empty" && (
            <Button
              icon="verified"
              onClick={() => full.mutate()}
              disabledReason={
                full.isPending
                  ? "Checking every entry…"
                  : everything
                    ? "Every entry was just checked."
                    : undefined
              }
            >
              {full.isPending ? "Checking…" : "Check everything"}
            </Button>
          )}
        </span>
      </div>
    </Panel>
  );
}
