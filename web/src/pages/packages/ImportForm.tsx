/**
 * Importing a signed package: the archive and its signature file. The hub checks the signature
 * against the owner keys and stores the archive; it never opens it, and importing installs
 * nothing anywhere.
 */
import { useState, type FormEvent } from "react";
import { Link } from "react-router";
import { Icon } from "../../ui/icons";
import { Button } from "../../ui/kit";
import { describeError } from "../../ui/states";
import { packagePath } from "./PackageTable";
import { usePackageCommands } from "./queries";
import { bytes, packageLabel } from "./tone";
import styles from "./Packages.module.css";

/** One file picker with its label, what is chosen and a hint. */
function FilePick({
  id,
  label,
  accept,
  hint,
  file,
  onFile,
}: {
  id: string;
  label: string;
  accept: string;
  hint: string;
  file: File | null;
  onFile: (file: File | null) => void;
}) {
  return (
    <div className={styles.field}>
      <label htmlFor={id}>{label}</label>
      <input
        id={id}
        type="file"
        accept={accept}
        className={styles.file}
        aria-describedby={`${id}-hint`}
        onChange={(e) => onFile(e.target.files?.[0] ?? null)}
      />
      <small id={`${id}-hint`}>{file ? `${file.name}, ${bytes(file.size)}` : hint}</small>
    </div>
  );
}

/** The import form; `onDone` closes it. */
export function ImportForm({ onDone, maxBytes }: { onDone: () => void; maxBytes: number }) {
  const { importPackage } = usePackageCommands();
  const [archive, setArchive] = useState<File | null>(null);
  const [signature, setSignature] = useState<File | null>(null);
  const tooBig = archive && archive.size > maxBytes ? archive : null;
  const missing = !archive
    ? "Choose the package archive."
    : !signature
      ? "Choose its signature file."
      : tooBig
        ? `The archive is larger than the store takes (${bytes(maxBytes)}).`
        : undefined;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (missing || !archive || !signature) return;
    importPackage.mutate({ archive, signature });
  };
  const done = importPackage.data;

  return (
    <form className={styles.importForm} onSubmit={submit} aria-label="Import a package">
      <div className={styles.importFields}>
        <FilePick
          id="pkg-archive"
          label="Package archive"
          accept=".zst,.tar.zst"
          hint="The <name>-<version>.tar.zst file."
          file={archive}
          onFile={(f) => {
            importPackage.reset();
            setArchive(f);
          }}
        />
        <FilePick
          id="pkg-signature"
          label="Signature file"
          accept=".toml"
          hint="The matching <name>-<version>.sig.toml file."
          file={signature}
          onFile={(f) => {
            importPackage.reset();
            setSignature(f);
          }}
        />
      </div>
      <p className={styles.soft}>
        The hub checks the signature against its owner keys. Importing installs nothing.
      </p>
      <div className={styles.formActions}>
        <Button
          type="submit"
          variant="primary"
          icon="download"
          disabledReason={importPackage.isPending ? "Importing…" : missing}
        >
          Import
        </Button>
        <Button variant="link" onClick={onDone}>
          Close
        </Button>
      </div>
      {importPackage.isError && (
        <p className={styles.bad} role="alert">
          <Icon name="alert" />
          {describeError(importPackage.error)}
        </p>
      )}
      {done && (
        <p className={styles.good} role="status">
          <Icon name="ok" draw />
          <span>
            {done.already_imported ? "Already in the store: " : "Imported "}
            <Link className={styles.inlineLink} to={packagePath(done)}>
              {packageLabel(done)}
            </Link>
            .
          </span>
        </p>
      )}
    </form>
  );
}
