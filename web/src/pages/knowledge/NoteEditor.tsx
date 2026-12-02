/**
 * Writing a note: its title, which host it is for (or every host), its tags and its Markdown,
 * with a Write / Preview switch drawn exactly as the note will read. Saving replaces the whole
 * note (the hub keeps no versions; the last save wins).
 */
import { useId, useState } from "react";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Segmented, Select } from "../../ui/fields";
import { Button, Panel } from "../../ui/kit";
import { Markdown } from "../../ui/Markdown";
import { EmptyState } from "../../ui/states";
import { Result } from "../incidents/Result";
import styles from "./Knowledge.module.css";

/** 256 KiB, the hub's limit for a note's body. */
const MAX_BODY = 256 * 1024;

type Draft = { title: string; host: string; tags: string; body: string };

/** Splits "backup, runbook" into tags. */
export function tagsOf(text: string): string[] {
  return [
    ...new Set(
      text
        .split(",")
        .map((t) => t.trim())
        .filter(Boolean),
    ),
  ];
}

/** The editor; `note` is null for a new one. `save` gets the hub's body. */
export function NoteEditor({
  note,
  hosts,
  host,
  save,
  onCancel,
}: {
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
  const [view, setView] = useState<"write" | "preview">("write");
  const [draft, setDraft] = useState<Draft>({
    title: note?.title ?? "",
    host: note?.host_id ? (hosts.find((h) => h.id === note.host_id)?.name ?? "") : host,
    tags: note?.tags.join(", ") ?? "",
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
          tags: tagsOf(draft.tags),
          body_markdown: draft.body,
        });
      }}
    >
      <Panel className={styles.card}>
        <div className={styles.formRow}>
          <div className={`${styles.field} ${styles.wide}`}>
            <label htmlFor={`${id}-title`}>Title</label>
            <input
              id={`${id}-title`}
              value={draft.title}
              placeholder="Restoring the NAS from backup"
              onChange={(e) => set({ title: e.target.value })}
            />
          </div>
          <Select
            label="For"
            layout="form"
            value={draft.host}
            onChange={(h) => set({ host: h })}
            options={[
              { value: "", label: "Every host" },
              ...hosts.map((h) => ({ value: h.name, label: h.name })),
            ]}
          />
          <div className={styles.field}>
            <label htmlFor={`${id}-tags`}>Tags</label>
            <input
              id={`${id}-tags`}
              value={draft.tags}
              placeholder="backup, runbook"
              aria-describedby={`${id}-tags-hint`}
              onChange={(e) => set({ tags: e.target.value })}
            />
            <small id={`${id}-tags-hint`}>Separate with commas.</small>
          </div>
        </div>
      </Panel>
      <Panel className={styles.card}>
        <div className={styles.cardBar}>
          <Segmented
            label="Body"
            value={view}
            onChange={setView}
            options={[
              { value: "write", label: "Write" },
              { value: "preview", label: "Preview" },
            ]}
          />
          <span className={styles.soft}>Markdown · {Math.ceil(bytes / 1024)} of 256 KiB</span>
        </div>
        <Collapse open>
          {view === "write" ? (
            <div className={styles.field}>
              <label htmlFor={`${id}-body`} className="visually-hidden">
                The note, in Markdown
              </label>
              <textarea
                id={`${id}-body`}
                value={draft.body}
                spellCheck
                onChange={(e) => set({ body: e.target.value })}
              />
            </div>
          ) : (
            <div className={`${styles.prose} ${styles.swapIn}`}>
              {draft.body.trim() ? (
                <Markdown text={draft.body} />
              ) : (
                <EmptyState>Nothing written yet.</EmptyState>
              )}
            </div>
          )}
        </Collapse>
        <div className={styles.formBar}>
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
        <Result of={save} success="Saved." />
      </Panel>
    </form>
  );
}
