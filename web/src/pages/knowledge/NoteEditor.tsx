/**
 * Writing a note, laid out like the rest of the app: the page's header is the title field itself
 * (under a small label saying whether the note is new), then where it belongs (the host it is
 * for, its tags) in one panel, then the note itself under its own heading, written on a stitched page with
 * a Write / Preview switch beside the heading, and Save at the end of the page. Saving replaces
 * the whole note (the hub keeps no versions; the last save wins).
 */
import { useId, useState } from "react";
import type { ReactNode } from "react";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Segmented, Select } from "../../ui/fields";
import { Button, Panel, SectionHeading } from "../../ui/kit";
import { Markdown } from "../../ui/Markdown";
import { EmptyState } from "../../ui/states";
import { everyHost, hostOption } from "../hosts/options";
import { Result } from "../incidents/Result";
import { useNoteList } from "./noteQueries";
import { TagField } from "./TagField";
import styles from "./Knowledge.module.css";
import editor from "./NoteEditor.module.css";

/** 256 KiB, the hub's limit for a note's body. */
const MAX_BODY = 256 * 1024;

type Draft = { title: string; host: string; tags: string[]; body: string };

/** The tags on any note, the most used first. */
function tagsInUse(notes: Schemas["NoteDto"][]): string[] {
  const count = new Map<string, number>();
  for (const n of notes) for (const t of n.tags) count.set(t, (count.get(t) ?? 0) + 1);
  return [...count.entries()]
    .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
    .map(([t]) => t);
}

/** The editor; `note` is null for a new one. `save` gets the hub's body. */
export function NoteEditor({
  note,
  hosts,
  host,
  save,
  onCancel,
  back,
}: {
  /** The way back, drawn at the top of the header. */
  back: ReactNode;
  note: Schemas["NoteDto"] | null;
  hosts: Schemas["HostDto"][];
  host: string;
  save: {
    mutate: (body: Schemas["NoteInput"]) => void;
    isPending: boolean;
    isSuccess: boolean;
    isError: boolean;
    error: unknown;
  };
  onCancel: () => void;
}) {
  const id = useId();
  const all = useNoteList(hosts, null, "");
  const [view, setView] = useState<"write" | "preview">("write");
  const [draft, setDraft] = useState<Draft>({
    title: note?.title ?? "",
    host: note?.host_id ? (hosts.find((h) => h.id === note.host_id)?.name ?? "") : host,
    tags: note?.tags ?? [],
    body: note?.body_markdown ?? "",
  });
  const set = (patch: Partial<Draft>) => setDraft({ ...draft, ...patch });
  const bytes = new TextEncoder().encode(draft.body).length;
  const missing = !draft.title.trim()
    ? "Give the note a title."
    : draft.title.trim().length > 200
      ? "The title has more than 200 characters."
      : bytes > MAX_BODY
        ? "The note is longer than 256 KiB."
        : undefined;

  return (
    <form
      className={styles.noteForm}
      aria-label={note ? "Edit the note" : "Write a note"}
      onSubmit={(e) => {
        e.preventDefault();
        if (missing) return;
        save.mutate({
          title: draft.title.trim(),
          host: draft.host || null,
          tags: draft.tags,
          body_markdown: draft.body,
        });
      }}
    >
      <Panel as="section" className={`${styles.header} ${editor.head}`}>
        {back}
        <label htmlFor={`${id}-title`} className={editor.eyebrow}>
          {note ? "Editing the note · title" : "New note · title"}
        </label>
        <input
          id={`${id}-title`}
          className={editor.titleInput}
          value={draft.title}
          placeholder="Restoring the NAS from backup"
          onChange={(e) => set({ title: e.target.value })}
        />
      </Panel>
      <section className={styles.section} aria-labelledby={`${id}-about`}>
        <SectionHeading id={`${id}-about`} note="the host it is for and its tags">
          Where it belongs
        </SectionHeading>
        <Panel className={editor.about}>
          <div className={editor.pair}>
            <Select
              label="For"
              layout="form"
              value={draft.host}
              onChange={(h) => set({ host: h })}
              options={[everyHost(""), ...hosts.map((h) => hostOption(h))]}
            />
            <TagField
              label="Tags"
              tags={draft.tags}
              known={tagsInUse((all.data ?? []).map((r) => r.note))}
              onChange={(tags) => set({ tags })}
            />
          </div>
        </Panel>
      </section>
      <section className={styles.section} aria-labelledby={`${id}-body-title`}>
        <div className={styles.sectionBar}>
          <SectionHeading
            id={`${id}-body-title`}
            note={`Markdown · ${Math.ceil(bytes / 1024)} of 256 KiB`}
          >
            The note
          </SectionHeading>
          <Segmented
            label="Show the note as"
            hideLabel
            value={view}
            onChange={setView}
            options={[
              { value: "write", label: "Write" },
              { value: "preview", label: "Preview" },
            ]}
          />
        </div>
        <Panel className={editor.page}>
          <Collapse open>
            {view === "write" ? (
              <div className={editor.sheet}>
                <label htmlFor={`${id}-body`} className="visually-hidden">
                  The note, in Markdown
                </label>
                <textarea
                  id={`${id}-body`}
                  value={draft.body}
                  spellCheck
                  placeholder={"## What to do\n\n1. First step\n2. Then…"}
                  onChange={(e) => set({ body: e.target.value })}
                />
              </div>
            ) : (
              <div className={`${styles.prose} ${styles.swapIn} ${editor.preview}`}>
                {draft.body.trim() ? (
                  <Markdown text={draft.body} />
                ) : (
                  <EmptyState>Nothing written yet.</EmptyState>
                )}
              </div>
            )}
          </Collapse>
          <div className={editor.band}>
            <span className={styles.soft}>
              Investigations read notes as background, never as permission.
            </span>
            <Button variant="link" onClick={onCancel}>
              Cancel
            </Button>
            <Button
              type="submit"
              variant="primary"
              disabledReason={save.isPending ? "Saving…" : missing}
            >
              {note ? "Save" : "Save the note"}
            </Button>
          </div>
        </Panel>
        <Result of={save} success="Saved." />
      </section>
    </form>
  );
}
