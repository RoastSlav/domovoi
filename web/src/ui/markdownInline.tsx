/**
 * Inline Markdown: code spans, bold, italic, links shown as text with their address, and
 * references such as `[incident:ID]`, which a caller may draw as a control.
 */
import { Fragment, type ReactNode } from "react";
import { localizeTimes } from "./localTimes";
import styles from "./Markdown.module.css";

/** The kinds of thing an answer may reference. */
export type RefKind = "incident" | "operation" | "host";

/** Draws one reference found in the text. */
export type RefRenderer = (kind: RefKind, id: string) => ReactNode;

/** Bold, italic and links inside text that holds no code. */
function emphasis(text: string, key: string, refs?: RefRenderer): ReactNode[] {
  const parts: ReactNode[] = [];
  // An underscore inside a word (a metric such as disk_used_pct) is never emphasis.
  const re =
    /(\*\*|(?<![A-Za-z0-9])__)(.+?)\1|(\*|(?<![A-Za-z0-9])_)(?!\s)(.+?)(?<!\s)\3(?![A-Za-z0-9])|\[([^\]]+)\]\(([^)\s]+)\)|\[(incident|operation|host):([A-Za-z0-9-]{1,64})\]/g;
  let last = 0;
  let m: RegExpExecArray | null;
  let n = 0;
  while ((m = re.exec(text))) {
    if (m.index > last) parts.push(text.slice(last, m.index));
    const k = `${key}-${n++}`;
    if (m[7] !== undefined) {
      parts.push(refs ? <Fragment key={k}>{refs(m[7] as RefKind, m[8]!)}</Fragment> : m[0]);
    } else if (m[2] !== undefined) parts.push(<strong key={k}>{emphasis(m[2], k, refs)}</strong>);
    else if (m[4] !== undefined) parts.push(<em key={k}>{m[4]}</em>);
    else
      parts.push(
        <span key={k}>
          {m[5]} <span className={styles.address}>({m[6]})</span>
        </span>,
      );
    last = m.index + m[0].length;
  }
  if (last < text.length) parts.push(text.slice(last));
  return parts;
}

/** Inline code first (nothing inside it is formatted), then emphasis in the rest. */
export function inline(text: string, key = "i", refs?: RefRenderer): ReactNode[] {
  // A code span still being written has no closing mark yet: hide its opening one.
  if ((text.match(/`/g) ?? []).length % 2 === 1) {
    const at = text.lastIndexOf("`");
    text = text.slice(0, at) + text.slice(at + 1);
  }
  return text.split(/(`[^`\n]+`)/).map((part, i) =>
    part.length > 2 && part.startsWith("`") && part.endsWith("`") ? (
      <code key={`${key}c${i}`} className={styles.code}>
        {part.slice(1, -1)}
      </code>
    ) : (
      <Fragment key={`${key}t${i}`}>{emphasis(localizeTimes(part), `${key}t${i}`, refs)}</Fragment>
    ),
  );
}
