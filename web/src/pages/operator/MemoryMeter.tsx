/**
 * How much of the conversation the Operator remembers, as a meter against the hub's limit. It
 * opens a card (hanging from it) that says what the model is given with each question: how the
 * question opens, which earlier messages go with it, and that it reads the host afresh.
 */
import { useEffect, useId, useRef, useState } from "react";
import { Meter } from "../../ui/Meter";
import { RowButton } from "../../ui/kit";
import type { Message } from "./data";
import { HISTORY_BYTES, MAX_TURNS, OVERVIEW_BYTES, TURN_BYTES, memoryOf, tokens } from "./memory";
import styles from "./MemoryMeter.module.css";

/** The meter; `host` is the conversation's host, or null for all hosts. */
export function MemoryMeter({
  messages,
  host,
  compact = false,
}: {
  messages: readonly Message[];
  host: string | null;
  /** In the side panel: the meter and its words on one short line. */
  compact?: boolean;
}) {
  const memory = memoryOf(messages);
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const cardId = useId();
  const forgot = memory.total - memory.remembered;
  // The full sentence is the meter's spoken label; the line itself stays short enough to fit.
  const words =
    memory.total === 0
      ? "Nothing to remember yet"
      : forgot > 0
        ? `Remembers the last ${memory.remembered} of ${memory.total} messages`
        : `Remembers all ${memory.total} message${memory.total === 1 ? "" : "s"}`;
  const short = forgot > 0 ? `Memory · last ${memory.remembered} of ${memory.total}` : "Memory";

  useEffect(() => {
    if (!open) return undefined;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    const onDown = (e: PointerEvent) => {
      if (!wrap.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("keydown", onKey);
    document.addEventListener("pointerdown", onDown);
    return () => {
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("pointerdown", onDown);
    };
  }, [open]);

  return (
    <div ref={wrap} className={`${styles.wrap} ${compact ? styles.compact : ""}`}>
      <RowButton
        className={styles.meter}
        aria-expanded={open}
        aria-controls={cardId}
        aria-label={`${words}; about ${tokens(memory.bytes)} of ${tokens(HISTORY_BYTES)} tokens. What the Operator is given`}
        onClick={() => setOpen(!open)}
      >
        <span className={styles.label}>{short}</span>
        <span className={styles.bar}>
          <Meter
            fill={memory.bytes / HISTORY_BYTES}
            tone={forgot > 0 ? "ochre" : "sage"}
            label={`${words}; about ${tokens(memory.bytes)} of ${tokens(HISTORY_BYTES)} tokens`}
          />
        </span>
        <span className={styles.size}>
          ~{tokens(memory.bytes)} / {tokens(HISTORY_BYTES)} tokens
        </span>
      </RowButton>
      {open && (
        <div
          id={cardId}
          className={styles.card}
          role="group"
          aria-label="What the Operator is given"
        >
          <p className={styles.cardTitle}>What the Operator is given with each question</p>
          <ol className={styles.steps}>
            <li>
              {host
                ? `An overview of ${host}, up to about ${tokens(OVERVIEW_BYTES)} tokens.`
                : "A summary of every host."}
            </li>
            <li>
              The newest earlier messages that fit: at most {MAX_TURNS}, about{" "}
              {tokens(HISTORY_BYTES)} tokens in all, each cut to about {tokens(TURN_BYTES)}, with
              secrets removed.
              {forgot > 0 &&
                ` The oldest ${forgot} no longer fit, so it does not see them; start a new chat to begin fresh.`}
            </li>
            <li>
              {host
                ? `Your question. It then reads ${host} afresh with read-only tools as it needs.`
                : "Your question. An all-hosts chat does not read hosts; pick a host for that."}
            </li>
          </ol>
          <p className={styles.note}>
            Token counts are estimates, at about four characters a token.
          </p>
        </div>
      )}
    </div>
  );
}
