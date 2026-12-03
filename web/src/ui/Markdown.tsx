/**
 * The Markdown a model or an owner writes, drawn as elements: paragraphs, lists, headings,
 * quotes, code blocks, pipe tables, rules, and inline code, bold and italic. It builds React elements and never injects HTML.
 * Links are shown as text with their address, never as links: the text is untrusted. Half-written
 * Markdown (while an answer streams in) draws sensibly: an open code fence runs to the end.
 */
import { Fragment, type ReactNode } from "react";
import styles from "./Markdown.module.css";

type Block =
  | { kind: "p"; text: string }
  | { kind: "h"; text: string; level: number }
  | { kind: "quote"; text: string }
  | { kind: "code"; text: string }
  | { kind: "list"; ordered: boolean; items: string[] }
  | { kind: "table"; head: string[]; rows: string[][] }
  | { kind: "rule" };

const BULLET = /^\s{0,3}[-*•]\s+/;
const NUMBER = /^\s{0,3}\d+[.)]\s+/;
const ROW = /^\s{0,3}\|.*\|\s*$/;
const DIVIDER = /^\s{0,3}\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/;

/** The cells of a `| a | b |` row. */
function cells(line: string): string[] {
  return line
    .trim()
    .replace(/^\|/, "")
    .replace(/\|$/, "")
    .split("|")
    .map((c) => c.trim());
}

/** Splits text into blocks. */
export function blocksOf(text: string): Block[] {
  const lines = text.replace(/\r\n/g, "\n").split("\n");
  const out: Block[] = [];
  let para: string[] = [];
  const flush = () => {
    if (para.length) out.push({ kind: "p", text: para.join("\n") });
    para = [];
  };
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!;
    if (/^\s*```/.test(line)) {
      flush();
      const code: string[] = [];
      for (i++; i < lines.length && !/^\s*```/.test(lines[i]!); i++) code.push(lines[i]!);
      out.push({ kind: "code", text: code.join("\n") });
      continue;
    }
    if (line.trim() === "") {
      flush();
      continue;
    }
    if (ROW.test(line) && i + 1 < lines.length && DIVIDER.test(lines[i + 1]!)) {
      flush();
      const head = cells(line);
      const rows: string[][] = [];
      for (i += 2; i < lines.length && ROW.test(lines[i]!); i++) rows.push(cells(lines[i]!));
      i--;
      out.push({ kind: "table", head, rows });
      continue;
    }
    if (/^\s{0,3}([-*_])(\s*\1){2,}\s*$/.test(line)) {
      flush();
      out.push({ kind: "rule" });
      continue;
    }
    const heading = line.match(/^\s{0,3}(#{1,6})\s+(.*)$/);
    if (heading) {
      flush();
      out.push({
        kind: "h",
        level: heading[1]!.length,
        text: heading[2]!.replace(/\s+#+\s*$/, ""),
      });
      continue;
    }
    if (/^\s{0,3}>\s?/.test(line)) {
      flush();
      const quote = [line.replace(/^\s{0,3}>\s?/, "")];
      while (i + 1 < lines.length && /^\s{0,3}>\s?/.test(lines[i + 1]!)) {
        quote.push(lines[++i]!.replace(/^\s{0,3}>\s?/, ""));
      }
      out.push({ kind: "quote", text: quote.join("\n") });
      continue;
    }
    const ordered = NUMBER.test(line);
    if (ordered || BULLET.test(line)) {
      flush();
      const marker = ordered ? NUMBER : BULLET;
      const items = [line.replace(marker, "")];
      // Later items of the same list, and indented lines that continue an item.
      while (i + 1 < lines.length) {
        const next = lines[i + 1]!;
        if (marker.test(next)) items.push(next.replace(marker, ""));
        else if (/^\s{2,}\S/.test(next)) items[items.length - 1] += `\n${next.trim()}`;
        else break;
        i++;
      }
      out.push({ kind: "list", ordered, items });
      continue;
    }
    para.push(line);
  }
  flush();
  return out;
}

/** Bold, italic and links inside text that holds no code. */
function emphasis(text: string, key: string): ReactNode[] {
  const parts: ReactNode[] = [];
  // An underscore inside a word (a metric such as disk_used_pct) is never emphasis.
  const re =
    /(\*\*|(?<![A-Za-z0-9])__)(.+?)\1|(\*|(?<![A-Za-z0-9])_)(?!\s)(.+?)(?<!\s)\3(?![A-Za-z0-9])|\[([^\]]+)\]\(([^)\s]+)\)/g;
  let last = 0;
  let m: RegExpExecArray | null;
  let n = 0;
  while ((m = re.exec(text))) {
    if (m.index > last) parts.push(text.slice(last, m.index));
    const k = `${key}-${n++}`;
    if (m[2] !== undefined) parts.push(<strong key={k}>{emphasis(m[2], k)}</strong>);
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
export function inline(text: string, key = "i"): ReactNode[] {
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
      <Fragment key={`${key}t${i}`}>{emphasis(part, `${key}t${i}`)}</Fragment>
    ),
  );
}

/**
 * Draws `text`. `tail` is placed at the end of the last block, such as a writing caret.
 * `document` draws an owner's note: heading levels in their sizes, framed tables, more air.
 */
export function Markdown({
  text,
  tail,
  document = false,
}: {
  text: string;
  tail?: ReactNode;
  document?: boolean;
}) {
  const blocks = blocksOf(text);
  return (
    <div className={`${styles.md} ${document ? styles.document : ""}`}>
      {blocks.map((b, i) => {
        const end = i === blocks.length - 1 ? tail : null;
        const k = `b${i}`;
        switch (b.kind) {
          case "h":
            return (
              <p key={k} className={styles.heading} data-level={b.level}>
                {inline(b.text, k)}
                {end}
              </p>
            );
          case "quote":
            return (
              <blockquote key={k} className={styles.quote}>
                {inline(b.text, k)}
                {end}
              </blockquote>
            );
          case "code":
            return (
              <pre key={k} className={styles.pre}>
                <code>{b.text}</code>
                {end}
              </pre>
            );
          case "rule":
            return <hr key={k} className={styles.rule} />;
          case "table":
            return (
              <div key={k} className={styles.tableWrap}>
                <table className={styles.table}>
                  <thead>
                    <tr>
                      {b.head.map((c, j) => (
                        <th key={j} scope="col">
                          {inline(c, `${k}h${j}`)}
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {b.rows.map((row, j) => (
                      <tr key={j}>
                        {b.head.map((_, c) => (
                          <td key={c}>{inline(row[c] ?? "", `${k}r${j}c${c}`)}</td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
                {end}
              </div>
            );
          case "list": {
            const List = b.ordered ? "ol" : "ul";
            return (
              <List key={k} className={styles.list}>
                {b.items.map((item, j) => (
                  <li key={j}>
                    {inline(item, `${k}-${j}`)}
                    {j === b.items.length - 1 ? end : null}
                  </li>
                ))}
              </List>
            );
          }
          default:
            return (
              <p key={k}>
                {inline(b.text, k)}
                {end}
              </p>
            );
        }
      })}
      {blocks.length === 0 && tail}
    </div>
  );
}
