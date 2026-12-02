/**
 * The body of the Operator's answer. While it works: what it is doing now (thinking, reading a
 * tool, writing) with the seconds it has taken, and each read as it starts and finishes. As text
 * streams in it flows in behind a stitched caret, drawn as Markdown. The hub's note that no tool
 * ran is shown apart from the answer, as a note about where the answer came from.
 */
import { Icon } from "../../ui/icons";
import { Markdown } from "../../ui/Markdown";
import { StitchWriting } from "../../ui/Stitch";
import { useNow } from "../attention/useNow";
import type { Message } from "./data";
import type { LiveAnswer } from "./live";
import { toolActivity } from "./tone";
import { useSmoothText } from "./useSmoothText";
import styles from "./MessageItem.module.css";

/** The hub adds this to an answer that read nothing (see the engine's chat answers). */
const NO_TOOL_NOTE = "No tool ran for this answer.";

/** Splits the hub's provenance note off the end of an answer. */
export function splitNote(text: string): { answer: string; note: string | null } {
  const at = text.lastIndexOf(`\n\n${NO_TOOL_NOTE}`);
  return at < 0
    ? { answer: text, note: null }
    : { answer: text.slice(0, at), note: text.slice(at + 2) };
}

/** What the Operator is doing now, in a few words. */
function phase(live: LiveAnswer | null, host: string | null): string {
  const reading = live?.tools.findLast((t) => !t.finished);
  if (reading) return `${toolActivity(reading.tool, host)}…`;
  if (live?.text) return "Writing";
  if (live?.tools.length) return "Thinking about what it read";
  return "Thinking";
}

function Working({
  since,
  live,
  host,
}: {
  since: string;
  live: LiveAnswer | null;
  host: string | null;
}) {
  const now = useNow(1000);
  const seconds = Math.max(0, Math.round((now - new Date(since).getTime()) / 1000));
  return (
    <p className={styles.working} role="status">
      <StitchWriting label="The Operator is working" />
      <span>{phase(live, host)}</span>
      <span className={styles.elapsed}>{seconds} s</span>
    </p>
  );
}

function Reads({ live, host }: { live: LiveAnswer; host: string | null }) {
  if (live.tools.length === 0) return null;
  return (
    <ul className={styles.reads} aria-label="What the Operator is reading">
      {live.tools.map((t, i) => (
        <li
          key={`${t.tool}-${i}`}
          data-state={t.finished ? (t.failed ? "failed" : "done") : "running"}
        >
          <Icon name={t.finished ? (t.failed ? "close" : "ok") : "running"} size={14} />
          {toolActivity(t.tool, host)}
        </li>
      ))}
    </ul>
  );
}

/** A pending answer: the work in progress and the text so far. */
export function PendingAnswer({
  message,
  live,
  host,
}: {
  message: Message;
  live: LiveAnswer | null;
  host: string | null;
}) {
  const text = useSmoothText(live?.text ?? "", true);
  const caret = <span className={styles.caret} aria-hidden="true" />;
  return (
    <>
      <Working since={message.created_at} live={live} host={host} />
      {live && <Reads live={live} host={host} />}
      {text && (
        <div className={styles.body} aria-live="polite" aria-busy="true">
          <Markdown text={text} tail={caret} />
        </div>
      )}
    </>
  );
}

/** A settled answer's text, with the provenance note apart. */
export function SettledAnswer({ text }: { text: string }) {
  const { answer, note } = splitNote(text);
  return (
    <>
      {answer && (
        <div className={styles.body}>
          <Markdown text={answer} />
        </div>
      )}
      {note && (
        <p className={styles.provenance}>
          <Icon name="info" size={14} />
          {note}
        </p>
      )}
    </>
  );
}
