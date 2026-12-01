/** One shell command to copy, with a line on what it does and a Copy button that says it worked. */
import { useState } from "react";
import { Button } from "../../ui/kit";
import styles from "./AddHost.module.css";

/** Shows `command` in machine type with a Copy button. */
export function CommandBlock({ what, command }: { what: string; command: string }) {
  const [copied, setCopied] = useState<"yes" | "no" | null>(null);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(command);
      setCopied("yes");
    } catch {
      setCopied("no");
    }
    window.setTimeout(() => setCopied(null), 2000);
  };
  return (
    <div className={styles.command}>
      <p className={styles.commandWhat}>{what}</p>
      <div className={styles.commandRow}>
        <pre>
          <code>{command}</code>
        </pre>
        <Button icon={copied === "yes" ? "check" : undefined} onClick={() => void copy()}>
          {copied === "yes" ? "Copied" : "Copy"}
        </Button>
      </div>
      <span className="visually-hidden" aria-live="polite">
        {copied === "yes"
          ? "Copied"
          : copied === "no"
            ? "Could not copy; select the text instead"
            : ""}
      </span>
    </div>
  );
}
