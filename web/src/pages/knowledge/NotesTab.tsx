/**
 * The Notes tab: the owner's runbooks and reminders, newest first, each row opening the note.
 * Investigations and the Operator read them as context, never as permission. A host narrows the
 * list to that host's notes and the global ones; words search them, best first, with a snippet.
 * New note and Import sit in the page's header, where every tab keeps its main action.
 */
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Panel, SectionHeading } from "../../ui/kit";
import { StitchedTile } from "../../ui/Stitch";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { Time } from "../incidents/Time";
import { hostIcon } from "../hosts/tone";
import { useNoteList } from "./noteQueries";
import { NoteTags } from "./NoteTags";
import styles from "./Knowledge.module.css";

/** The address that starts a new note, for one host when one is chosen. */
export function newNotePath(host: string | null): string {
  return `/knowledge/notes/new${host ? `?host=${encodeURIComponent(host)}` : ""}`;
}

/** The tab. The import form opens at the top of the page, with the page's other forms. */
export function NotesTab({
  hosts,
  host,
  q,
  action,
}: {
  hosts: Schemas["HostDto"][];
  host: Schemas["HostDto"] | null;
  q: string;
  /** A control beside the heading, where the page has no header of its own (a host's tab). */
  action?: React.ReactNode;
}) {
  const notes = useNoteList(hosts, host?.name ?? null, q);
  const hostOf = (id: string | null | undefined) => (id ? hosts.find((h) => h.id === id) : null);

  return (
    <section className={styles.section} aria-labelledby="notes-title">
      <div className={styles.sectionBar}>
        <SectionHeading id="notes-title" note="investigations and the Operator read these">
          Notes
        </SectionHeading>
        {action}
      </div>
      {notes.isPending ? (
        <Loading label="Reading notes" delay={300} />
      ) : notes.isError ? (
        <LoadError error={notes.error} onRetry={() => void notes.refetch()} />
      ) : notes.data.length === 0 ? (
        <Panel>
          <EmptyPanel title={q ? "No note matches" : "No notes yet"}>
            {q
              ? "Try other words."
              : "Write down how things are set up and how to fix them: investigations read it."}
          </EmptyPanel>
        </Panel>
      ) : (
        <Panel as="ul" className={`${styles.groups} ${styles.lines} ${styles.noteList} stagger`}>
          {notes.data.map(({ note, snippet }) => {
            const on = hostOf(note.host_id);
            const name = note.host_id ? (on?.name ?? "a removed host") : "Every host";
            const tone = note.host_id ? "sage" : "blue";
            return (
              <li key={note.id} className={`${styles.line} ${styles.noteRow}`} data-tone={tone}>
                <StitchedTile tone={tone} label={note.host_id ? `For ${name}` : "For every host"}>
                  <Icon name={on ? hostIcon(on) : "hosts"} size={18} />
                </StitchedTile>
                <span className={styles.what}>
                  <Link className={styles.rowLink} to={`/knowledge/notes/${note.id}`}>
                    {note.title}
                  </Link>
                  <small>
                    {name} · changed <Time at={note.updated_at} />
                  </small>
                  {snippet && <small className={styles.snippet}>{snippet}</small>}
                </span>
                <span className={styles.tags}>
                  <NoteTags tags={note.tags} max={3} />
                </span>
                <Icon name="chevron" className={styles.chevron} />
              </li>
            );
          })}
        </Panel>
      )}
    </section>
  );
}
