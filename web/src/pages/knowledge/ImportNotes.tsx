/**
 * Importing Markdown files as notes: up to 200 `.md` files at once, for every host or one. Each
 * file's first `# ` heading becomes its title; a title already there is skipped, and the hub
 * says which files it skipped and why.
 */
import { useId, useState } from "react";
import type { Schemas } from "../../api/client";
import { Select } from "../../ui/fields";
import { Button } from "../../ui/kit";
import { Result } from "../incidents/Result";
import { useNoteCommands } from "./noteQueries";
import styles from "./Knowledge.module.css";

/** The form. */
export function ImportNotes({
  hosts,
  host,
  onDone,
}: {
  hosts: Schemas["HostDto"][];
  host: string;
  onDone: () => void;
}) {
  const id = useId();
  const { importFiles } = useNoteCommands();
  const [files, setFiles] = useState<File[]>([]);
  const [scope, setScope] = useState(host);
  const report = importFiles.data;
  const missing =
    files.length === 0
      ? "Choose one or more .md files."
      : files.length > 200
        ? "At most 200 files at once."
        : undefined;

  return (
    <form
      className={styles.form}
      aria-label="Import notes"
      onSubmit={(e) => {
        e.preventDefault();
        if (!missing) importFiles.mutate({ files, host: scope });
      }}
    >
      <div className={styles.formRow}>
        <div className={styles.field}>
          <label htmlFor={`${id}-files`}>Markdown files</label>
          <input
            id={`${id}-files`}
            className={styles.file}
            type="file"
            accept=".md,text/markdown"
            multiple
            onChange={(e) => setFiles([...(e.target.files ?? [])])}
          />
          <small>The first “# ” heading of each file becomes its title.</small>
        </div>
        <Select
          label="For"
          layout="form"
          value={scope}
          onChange={setScope}
          options={[
            { value: "", label: "Every host" },
            ...hosts.map((h) => ({ value: h.name, label: h.name })),
          ]}
        />
      </div>
      <div className={styles.formBar}>
        <span className={styles.soft}>
          {files.length > 0 ? `${files.length} chosen` : "Nothing chosen yet"}
        </span>
        <Button variant="link" onClick={onDone}>
          Close
        </Button>
        <Button
          type="submit"
          variant="primary"
          disabledReason={importFiles.isPending ? "Importing…" : missing}
        >
          Import
        </Button>
      </div>
      <Result
        of={importFiles}
        success={
          report
            ? `Imported ${report.created} ${report.created === 1 ? "note" : "notes"}${report.skipped ? `, skipped ${report.skipped}` : ""}.`
            : "Imported."
        }
      />
      {report && report.skipped_files.length > 0 && (
        <ul className={styles.skipped}>
          {report.skipped_files.map((s) => (
            <li key={s.name}>
              <span className={styles.mono}>{s.name}</span>: {s.reason}
            </li>
          ))}
        </ul>
      )}
    </form>
  );
}
