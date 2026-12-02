/**
 * One note: its header (title, which host, tags, when it changed, Edit and Delete), then the note
 * drawn from its Markdown at a readable width. Edit swaps the same place for the editor;
 * `/knowledge/notes/new` opens straight into it.
 */
import { useNavigate, useParams, useSearchParams } from "react-router";
import { Link } from "react-router";
import { Hanging } from "../../ui/Hanging";
import { Icon } from "../../ui/icons";
import { Button, Chip, Panel } from "../../ui/kit";
import { Markdown } from "../../ui/Markdown";
import { LoadError, Loading } from "../../ui/states";
import { useHostList } from "../hosts/queries";
import { Result } from "../incidents/Result";
import { Time } from "../incidents/Time";
import { NoteEditor } from "./NoteEditor";
import { useNote, useNoteCommands } from "./noteQueries";
import styles from "./Knowledge.module.css";

const NOTES = "/knowledge?tab=notes";

function Back() {
  return (
    <Link to={NOTES} className={styles.back}>
      <Icon name="back" />
      Notes
    </Link>
  );
}

/** The note page. */
export function NotePage() {
  const { id = "" } = useParams();
  const isNew = id === "new";
  const [params, setParams] = useSearchParams();
  const editing = isNew || params.get("edit") === "1";
  const navigate = useNavigate();
  const hosts = useHostList();
  const note = useNote(id, !isNew);
  const { create, save, remove } = useNoteCommands();
  const setEditing = (on: boolean) => setParams(on ? { edit: "1" } : {}, { replace: true });

  if (hosts.isPending || (!isNew && note.isPending)) return <Loading label="Opening the note" />;
  if (hosts.isError) return <LoadError error={hosts.error} onRetry={() => void hosts.refetch()} />;
  if (!isNew && note.isError) {
    return <LoadError error={note.error} onRetry={() => void note.refetch()} />;
  }
  const n = isNew ? null : (note.data ?? null);
  const on = n?.host_id ? hosts.data.find((h) => h.id === n.host_id)?.name : null;

  if (editing) {
    return (
      <article className={styles.detail} aria-labelledby="note-title">
        <Panel as="section" className={styles.header}>
          <Back />
          <h1 id="note-title" className={styles.title}>
            {n ? `Editing “${n.title}”` : "A new note"}
          </h1>
        </Panel>
        <NoteEditor
          key={n?.id ?? "new"}
          note={n}
          hosts={hosts.data}
          host={params.get("host") ?? ""}
          save={{
            ...(n ? save : create),
            mutate: (body) =>
              n
                ? save.mutate({ id: n.id, body }, { onSuccess: () => setEditing(false) })
                : create.mutate(body, {
                    onSuccess: (made) =>
                      void navigate(`/knowledge/notes/${made.id}`, { replace: true }),
                  }),
          }}
          onCancel={() => (n ? setEditing(false) : void navigate(NOTES))}
        />
      </article>
    );
  }
  if (!n) return null;

  return (
    <article className={styles.detail} aria-labelledby="note-title">
      <Panel as="section" className={styles.header}>
        <Back />
        <h1 id="note-title" className={styles.title}>
          {n.title}
        </h1>
        <div className={styles.statusLine}>
          <Chip icon="hosts">{on ?? "Every host"}</Chip>
          {n.tags.map((t) => (
            <Chip key={t}>{t}</Chip>
          ))}
          <span className={styles.soft}>
            changed <Time at={n.updated_at} />
          </span>
        </div>
        <div className={styles.controlRow}>
          <Button variant="primary" icon="note" onClick={() => setEditing(true)}>
            Edit
          </Button>
          <Hanging label="Delete…" icon="trash" danger align="left" cardLabel="Confirm delete">
            {(close) => (
              <>
                <p className={styles.hangTitle}>Delete “{n.title}”?</p>
                <p className={styles.soft}>
                  Investigations stop reading it. The hub keeps no copy, so this cannot be undone.
                </p>
                <div className={styles.hangActions}>
                  <Button variant="link" onClick={close}>
                    Keep it
                  </Button>
                  <Button
                    variant="danger"
                    icon="trash"
                    onClick={() => remove.mutate(n.id, { onSuccess: () => void navigate(NOTES) })}
                    disabledReason={remove.isPending ? "Deleting…" : undefined}
                  >
                    Delete the note
                  </Button>
                </div>
              </>
            )}
          </Hanging>
        </div>
        <Result of={remove} success="Deleted." />
      </Panel>
      <Panel className={`${styles.card} ${styles.prose}`}>
        <Markdown text={n.body_markdown} />
      </Panel>
    </article>
  );
}
