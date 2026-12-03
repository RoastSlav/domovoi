/**
 * The body of the Operator's answer. While it works: what it is doing now (thinking, reading a
 * tool, writing) with the seconds it has taken, and each read as it starts and finishes. As text
 * streams in it flows in behind a stitched caret, drawn as Markdown. The hub's note that no tool
 * ran is cut off the answer; the reads row shows it as one small chip.
 */
import { Icon } from "../../ui/icons";
import { Markdown } from "../../ui/Markdown";
import type { Message } from "./data";
import type { LiveAnswer } from "./live";
import { drawRef, withoutCarded } from "./Refs";
import { withoutRefs } from "./refData";
import { WorkingLine } from "./Thread";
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
  const text = useSmoothText(withoutRefs(live?.text ?? ""), true);
  const caret = <span className={styles.caret} aria-hidden="true" />;
  return (
    <>
      <WorkingLine since={message.created_at} doing={phase(live, host)} />
      {live && <Reads live={live} host={host} />}
      {text && (
        <div className={styles.body} aria-live="polite" aria-busy="true">
          <Markdown text={text} tail={caret} />
        </div>
      )}
    </>
  );
}

/**
 * A settled answer's text, without the provenance note. `reveal` lets an answer that has only
 * just arrived in one piece flow in, as a streamed one does.
 */
export function SettledAnswer({ text, reveal = false }: { text: string; reveal?: boolean }) {
  const answer = withoutCarded(splitNote(text).answer);
  const shown = useSmoothText(answer, reveal);
  const writing = reveal && shown.length < answer.length;
  return (
    <>
      {answer && (
        <div className={styles.body} aria-busy={writing || undefined}>
          <Markdown
            text={shown}
            refs={writing ? undefined : drawRef}
            tail={writing ? <span className={styles.caret} aria-hidden="true" /> : undefined}
          />
        </div>
      )}
    </>
  );
}
