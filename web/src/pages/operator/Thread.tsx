/**
 * The pieces every chat in the app is drawn with, so none feels second class: a thread on a
 * running stitch, the owner's question with its linen badge, and the Operator's answer with its
 * stitched domovoi badge, whose ring turns while it works. The Operator page and the incident's
 * Ask both use them.
 */
import type { ReactNode } from "react";
import { DomovoiMark } from "../../ui/Domovoi";
import { Icon } from "../../ui/icons";
import { StitchWriting } from "../../ui/Stitch";
import { useNow } from "../attention/useNow";
import styles from "./MessageItem.module.css";

/** The list the steps sit in; its newest steps arrive one after another when it first shows. */
export function Thread({ label, children }: { label: string; children: ReactNode }) {
  return (
    <ol className={styles.thread} aria-label={label}>
      {children}
    </ol>
  );
}

/** The owner's question. */
export function QuestionStep({
  who = "You",
  when,
  sending = false,
  fresh = false,
  children,
}: {
  who?: string;
  /** The time, already drawn (a relative time element). */
  when?: ReactNode;
  /** Sent from this page and not stored yet. */
  sending?: boolean;
  /** Arrived while the thread was open: it rises in. */
  fresh?: boolean;
  children: ReactNode;
}) {
  return (
    <li className={`${styles.step} ${fresh ? styles.fresh : ""}`}>
      <span className={`${styles.badge} ${styles.youBadge}`} aria-hidden="true">
        <Icon name="question" size={16} />
      </span>
      <div className={styles.content}>
        <div className={styles.who}>
          <span>{who}</span>
          {sending ? <span className={styles.sending}>Sending…</span> : when}
        </div>
        <p className={styles.questionText}>{children}</p>
      </div>
    </li>
  );
}

/** The Operator's badge: the domovoi mark in a stitched ring that turns while it works. */
function OperatorBadge({ working }: { working: boolean }) {
  return (
    <span className={`${styles.badge} ${styles.operatorBadge}`} data-working={working || undefined}>
      <svg className={styles.ring} viewBox="0 0 36 36" aria-hidden="true" focusable="false">
        <circle cx="18" cy="18" r="16.5" pathLength="100" />
      </svg>
      <DomovoiMark size={18} />
    </span>
  );
}

/** The Operator's answer: its header line (name, a state, the time) and the body. */
export function AnswerStep({
  working,
  tag,
  when,
  fresh = false,
  children,
}: {
  working: boolean;
  tag?: ReactNode;
  when?: ReactNode;
  fresh?: boolean;
  children: ReactNode;
}) {
  return (
    <li className={`${styles.step} ${fresh ? styles.fresh : ""}`}>
      <OperatorBadge working={working} />
      <div className={styles.content}>
        <div className={styles.who}>
          <span>Operator</span>
          {tag}
          {when}
        </div>
        {children}
      </div>
    </li>
  );
}

/** What the Operator is doing now, with the seconds it has taken. */
export function WorkingLine({ since, doing }: { since: string; doing: string }) {
  const now = useNow(1000);
  const seconds = Math.max(0, Math.round((now - new Date(since).getTime()) / 1000));
  return (
    <p className={styles.working} role="status">
      <StitchWriting label="The Operator is working" />
      <span>{doing}</span>
      <span className={styles.elapsed}>{seconds} s</span>
    </p>
  );
}
