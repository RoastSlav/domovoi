/**
 * The log lines, oldest first, with a separator when the day changes. Each line shows its time,
 * level, module, message and fields as chips; matches of the filter are marked. Opening a line
 * shows its exact time, full module and every field on its own line, ready to copy. The list keeps
 * to the newest line while it is at the bottom, and offers a jump back when scrolled up.
 */
import { Fragment, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { Collapse } from "../../ui/Collapse";
import { CopyButton } from "../../ui/CopyButton";
import { Button, RowButton } from "../../ui/kit";
import { StitchBand } from "../../ui/Stitch";
import { asText, clockOf, dayOf, levelWord, shortTarget, splitMessage, type Line } from "./logs";
import { levelTone } from "./tone";
import styles from "./Log.module.css";

/** `text` with every word of `query` marked. */
function marked(text: string, query: string): ReactNode {
  const words = query.split(/\s+/).filter(Boolean);
  if (!words.length) return text;
  const re = new RegExp(
    `(${words.map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|")})`,
    "gi",
  );
  return text.split(re).map((part, i) => (i % 2 ? <mark key={i}>{part}</mark> : part));
}

function Row({
  line,
  query,
  open,
  drawn,
  onToggle,
}: {
  line: Line;
  query: string;
  open: boolean;
  drawn: boolean;
  onToggle: () => void;
}) {
  const { text, fields } = splitMessage(line.message);
  const clock = clockOf(line.at);
  const tone = levelTone(line.level);
  return (
    <li className={styles.line} data-level={tone} data-open={open || undefined}>
      <RowButton className={styles.lineButton} aria-expanded={open} onClick={onToggle}>
        <time dateTime={line.at} className={styles.time}>
          {clock.time}
          <span>{clock.ms}</span>
        </time>
        <span className={`${styles.level} ${styles[`lv_${tone}`]}`}>{levelWord(line.level)}</span>
        <span className={styles.target}>{marked(shortTarget(line.target), query)}</span>
        <span className={styles.message}>
          <span className={styles.text}>{marked(text, query)}</span>
          {fields.map((f, i) => (
            <span key={`${f.key}${i}`} className={styles.fieldChip}>
              <span>{f.key}</span>
              {marked(f.value, query)}
            </span>
          ))}
        </span>
      </RowButton>
      <Collapse open={open}>
        {drawn && (
          <div className={styles.detail}>
            <dl>
              <div>
                <dt>At</dt>
                <dd>{line.at}</dd>
              </div>
              <div>
                <dt>Module</dt>
                <dd>{line.target}</dd>
              </div>
              {fields.map((f, i) => (
                <div key={`${f.key}${i}`}>
                  <dt>{f.key}</dt>
                  <dd>{f.value}</dd>
                </div>
              ))}
            </dl>
            <CopyButton text={asText([line])} label="Copy this line" variant="link" />
          </div>
        )}
      </Collapse>
    </li>
  );
}

/** The list of `lines`, marking `query`. */
export function LogList({
  lines,
  query,
  wrap,
}: {
  lines: readonly Line[];
  query: string;
  wrap: boolean;
}) {
  const box = useRef<HTMLOListElement>(null);
  const [atEnd, setAtEnd] = useState(true);
  const [open, setOpen] = useState<string | null>(null);
  const [last, setLast] = useState<string | null>(null);
  if (open && open !== last) setLast(open);
  const newest = lines.at(-1)?.at;

  // New lines arrive at the bottom: follow them while the reader is already there.
  useLayoutEffect(() => {
    const el = box.current;
    if (el && atEnd) el.scrollTop = el.scrollHeight;
    // eslint-disable-next-line react-hooks/exhaustive-deps -- only when the newest line changes
  }, [newest, lines.length]);

  const onScroll = () => {
    const el = box.current;
    if (el) setAtEnd(el.scrollHeight - el.scrollTop - el.clientHeight < 24);
  };
  const toEnd = () => {
    const el = box.current;
    const reduce = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    el?.scrollTo({ top: el.scrollHeight, behavior: reduce ? "auto" : "smooth" });
  };

  return (
    <div className={styles.listWrap}>
      <ol
        ref={box}
        className={`${styles.list} ${wrap ? styles.wrap : ""}`}
        aria-label="Agent log, oldest first"
        onScroll={onScroll}
        tabIndex={0}
      >
        {lines.map((line, i) => {
          const key = `${line.at}-${i}`;
          const day = dayOf(line.at);
          const newDay = i === 0 || dayOf(lines[i - 1]!.at) !== day;
          return (
            <Fragment key={key}>
              {newDay && (
                <li className={styles.day} aria-label={day}>
                  <StitchBand />
                  <span>{day}</span>
                </li>
              )}
              <Row
                line={line}
                query={query}
                open={open === key}
                drawn={last === key}
                onToggle={() => setOpen(open === key ? null : key)}
              />
            </Fragment>
          );
        })}
      </ol>
      {!atEnd && (
        <div className={styles.jump}>
          <Button icon="arrowDown" onClick={toEnd}>
            Newest
          </Button>
        </div>
      )}
    </div>
  );
}
