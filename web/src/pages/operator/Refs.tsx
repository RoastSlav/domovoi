/**
 * References in an answer drawn as controls: an inline chip with the thing's current name, and
 * under the answer a card for each of the first few, with its status, context and an Open button.
 */
import { Link } from "react-router";
import { Icon } from "../../ui/icons";
import { StatusText } from "../../ui/kit";
import type { RefKind } from "../../ui/markdownInline";
import { type Ref, refsIn, useRefInfo } from "./refData";
import kit from "../../ui/kit.module.css";
import styles from "./Refs.module.css";

/** The most cards shown under one answer; the rest stay inline chips. */
const MAX_CARDS = 3;

/** One reference inside the text: a link chip named after what it points at. */
export function RefChip({ kind, id }: { kind: RefKind; id: string }) {
  const info = useRefInfo({ kind, id });
  if (info.state !== "found") {
    return (
      <span className={styles.chipQuiet} data-state={info.state}>
        <Icon name={info.icon} size={12} />
        {info.state === "gone" ? `removed ${info.word}` : info.word}
      </span>
    );
  }
  return (
    <Link
      className={styles.chip}
      to={info.to}
      title={`Open ${info.word.toLowerCase()}: ${info.name}`}
    >
      <Icon name={info.icon} size={12} />
      <span className={styles.chipName}>{info.name}</span>
    </Link>
  );
}

/** Draws a reference for the answer's Markdown. */
export const drawRef = (kind: RefKind, id: string) => <RefChip kind={kind} id={id} />;

function RefCard({ refTo }: { refTo: Ref }) {
  const info = useRefInfo(refTo);
  if (info.state === "gone") return null;
  if (info.state === "loading") {
    return <li className={styles.card} data-state="loading" aria-hidden="true" />;
  }
  return (
    <li className={styles.card}>
      <span className={styles.icon}>
        <Icon name={info.icon} size={16} />
      </span>
      <span className={styles.text}>
        <span className={styles.word}>{info.word}</span>
        <span className={styles.name}>{info.name}</span>
        <span className={styles.meta}>
          <StatusText tone={info.status.tone} icon={info.status.icon}>
            {info.status.label}
          </StatusText>
          {info.context && <span className={styles.context}>{info.context}</span>}
        </span>
      </span>
      <Link
        to={info.to}
        className={`${kit.button} ${kit.plain} ${kit.small} ${styles.open}`}
        aria-label={`Open ${info.word.toLowerCase()} ${info.name}`}
      >
        Open
        <Icon name="chevron" size={13} />
      </Link>
    </li>
  );
}

/** Cards for the first references in `text`, or nothing when it cites none. */
export function RefCards({ text }: { text: string }) {
  const refs = refsIn(text).slice(0, MAX_CARDS);
  if (refs.length === 0) return null;
  return (
    <ul className={styles.cards} aria-label="Mentioned in this answer">
      {refs.map((r) => (
        <RefCard key={`${r.kind}:${r.id}`} refTo={r} />
      ))}
    </ul>
  );
}
