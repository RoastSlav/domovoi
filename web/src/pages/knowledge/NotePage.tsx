/**
 * One note, laid out like a host's page: its tile (the host's machine, or the fleet) and title,
 * a row of facts (which host, tags, when it changed), Edit and Delete; then the note itself on a
 * stitched page, drawn from its Markdown as a document at a readable width. Edit swaps the same place for the editor;
 * `/knowledge/notes/new` opens straight into it.
 */
import { useNavigate, useParams, useSearchParams } from "react-router";
import { Link } from "react-router";
import { Hanging } from "../../ui/Hanging";
import { Icon } from "../../ui/icons";
import { Button, Panel, SectionHeading } from "../../ui/kit";
import { Markdown } from "../../ui/Markdown";
import { LoadError, Loading } from "../../ui/states";
import { StitchedTile } from "../../ui/Stitch";
import { useHostList } from "../hosts/queries";
import { Result } from "../incidents/Result";
import { Time } from "../incidents/Time";
import { hostIcon } from "../hosts/tone";
import { NoteEditor } from "./NoteEditor";
import { NoteTags } from "./NoteTags";
import { useNote, useNoteCommands } from "./noteQueries";
import styles from "./Knowledge.module.css";
import page from "./NoteEditor.module.css";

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
  const onHost = n?.host_id ? hosts.data.find((h) => h.id === n.host_id) : undefined;
  const on = n?.host_id ? (onHost?.name ?? "a removed host") : null;

  if (editing) {
    return (
      <article className={styles.detail} aria-label={n ? `Editing ${n.title}` : "A new note"}>
        <NoteEditor
          back={<Back />}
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
        <div className={page.identity}>
          <StitchedTile
            tone={n.host_id ? "sage" : "blue"}
            label={on ? `A note for ${on}` : "A note for every host"}
          >
            <Icon name={onHost ? hostIcon(onHost) : "hosts"} size={20} />
          </StitchedTile>
          <div className={page.identityText}>
            <h1 id="note-title" className={styles.title}>
              {n.title}
            </h1>
            <span className={styles.soft}>
              Investigations and the Operator read it as background, never as permission.
            </span>
          </div>
        </div>
        <dl className={page.facts}>
          <div>
            <dt>For</dt>
            <dd>
              {onHost ? (
                <Link className={page.hostLink} to={`/hosts/${encodeURIComponent(onHost.name)}`}>
                  <Icon name={hostIcon(onHost)} size={16} />
                  {onHost.name}
                </Link>
              ) : (
                <span className={page.hostLink}>
                  <Icon name="hosts" size={16} />
                  {on ?? "Every host"}
                </span>
              )}
            </dd>
          </div>
          <div>
            <dt>Tags</dt>
            <dd>{n.tags.length ? <NoteTags tags={n.tags} /> : "None"}</dd>
          </div>
          <div>
            <dt>Changed</dt>
            <dd>
              <Time at={n.updated_at} />
            </dd>
          </div>
        </dl>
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
      <section className={styles.section} aria-labelledby="note-body-title">
        <SectionHeading id="note-body-title" note="as investigations read it">
          The note
        </SectionHeading>
        <Panel className={page.page}>
          <div className={page.reading}>
            {n.body_markdown.trim() ? (
              <Markdown text={n.body_markdown} document />
            ) : (
              <p className={styles.soft}>Nothing written yet. Edit the note to add its steps.</p>
            )}
          </div>
        </Panel>
      </section>
    </article>
  );
}
