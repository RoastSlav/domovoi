/** One search result: the thing's stitched tile, its name with the matched letters marked, a
 * quiet line of where and when, the text around a match further down, and its state. */
import type { ReactNode } from "react";
import { Icon } from "../../ui/icons";
import { StatusText } from "../../ui/kit";
import { StitchedTile } from "../../ui/Stitch";
import type { Hit } from "./hits";
import styles from "./Search.module.css";

/** `text` with the ranges in `marks` set as marked words. */
export function Marked({
  text,
  marks,
}: {
  text: string;
  marks?: ReadonlyArray<readonly [number, number]>;
}) {
  if (!marks?.length) return <>{text}</>;
  const parts: ReactNode[] = [];
  let at = 0;
  for (const [start, end] of marks) {
    if (start < at || end > text.length || start >= end) continue;
    if (start > at) parts.push(text.slice(at, start));
    parts.push(
      <mark key={start} className={styles.mark}>
        {text.slice(start, end)}
      </mark>,
    );
    at = end;
  }
  parts.push(text.slice(at));
  return <>{parts}</>;
}

/** The inside of a result row; the palette and the page wrap it in their own target. */
export function HitBody({ hit, selected }: { hit: Hit; selected?: boolean }) {
  return (
    <>
      <StitchedTile tone={hit.tone} label={hit.state?.label ?? hit.kind}>
        <Icon name={hit.icon} size={15} />
      </StitchedTile>
      <span className={styles.words}>
        <span className={styles.title}>
          <Marked text={hit.title} marks={hit.marks} />
        </span>
        {(hit.meta.length > 0 || hit.when) && (
          <span className={styles.meta}>{[...hit.meta, hit.when].filter(Boolean).join(" · ")}</span>
        )}
        {hit.snippet && (
          <span className={styles.snippet}>
            <Marked text={hit.snippet} marks={hit.snippetMarks} />
          </span>
        )}
      </span>
      <span className={styles.end}>
        {hit.state && (
          <StatusText tone={hit.state.tone} icon={hit.state.icon}>
            {hit.state.label}
          </StatusText>
        )}
        <span
          className={styles.enter}
          data-shown={selected || undefined}
          data-chevron
          aria-hidden="true"
        >
          <Icon name="chevron" size={14} />
        </span>
      </span>
    </>
  );
}

/** Three stitches sewn in turn while a search runs; they show only after a 300ms wait. */
export function Sewing({ shown }: { shown: boolean }) {
  return (
    <span className={styles.busy} data-shown={shown || undefined} aria-hidden="true">
      <span />
      <span />
      <span />
    </span>
  );
}
