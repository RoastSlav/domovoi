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

/** The refs of `text` that get a card under it: the first few, once each. */
function carded(text: string): Set<string> {
  return new Set(
    refsIn(text)
      .slice(0, MAX_CARDS)
      .map((r) => `${r.kind}:${r.id}`),
  );
}

/**
 * `text` without the tags its cards already show, and the space or dash that led into each,
 * so a thing is named once in the prose and opened from its card rather than shown three times.
 */
export function withoutCarded(text: string): string {
  const shown = carded(text);
  return (
    text
      .replace(
        /(?:[^\S\n]*[—–:])?[^\S\n]*\[(incident|operation|host):([A-Za-z0-9-]{1,64})\]/g,
        (tag, kind, id) => (shown.has(`${kind}:${id}`) ? "" : tag),
      )
      // A bare id the model wrote out, such as "(operation 01a23aef‑327d‑…)": the card names it.
      .replace(/[^\S\n]*\((?:incident|operation|host)?[^\S\n]*[0-9a-f]{8}[0-9a-f‑-]{20,}\)/gi, "")
      // A tag used as the name leaves its emphasis empty, such as "The incident ** on".
      .replace(/(^|[^\S\n])(\*\*|__)[^\S\n]*\2(?=[^\S\n]|$|[.,;:!?])/gm, "")
      // And a dash it trailed, such as "succeeded –" at the end of a line.
      .replace(/[^\S\n]+[—–][^\S\n]*$/gm, "")
      .replace(/[^\S\n]+$/gm, "")
  );
}

/** Draws a reference left in the text, one past the cards, for the answer's Markdown. */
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
        <span className={styles.word}>
          {info.word}
          {info.short && <span className={styles.short}>{info.short}</span>}
        </span>
        <span className={styles.name}>{info.name}</span>
        <span className={styles.meta}>
          <StatusText tone={info.status.tone} icon={info.status.icon}>
            {info.status.label}
          </StatusText>
          {info.context && <span className={styles.context}>{info.context}</span>}
          {info.waiting && (
            <span className={styles.waiting}>
              <Icon name="approval" size={13} />
              {info.waiting}
            </span>
          )}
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
