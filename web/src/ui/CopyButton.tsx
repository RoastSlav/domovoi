/** A Copy button that copies `text` and says, visibly and to screen readers, whether it worked. */
import { useState } from "react";
import { Button } from "./kit";

/** Copies `text`; `label` names what is copied for screen readers ("Copy the output"). */
export function CopyButton({
  text,
  label,
  variant = "plain",
}: {
  text: string;
  label?: string;
  variant?: "plain" | "link";
}) {
  const [copied, setCopied] = useState<"yes" | "no" | null>(null);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied("yes");
    } catch {
      setCopied("no");
    }
    window.setTimeout(() => setCopied(null), 2000);
  };
  return (
    <>
      <Button
        variant={variant}
        icon={copied === "yes" ? "check" : "copy"}
        aria-label={label}
        onClick={() => void copy()}
      >
        {copied === "yes" ? "Copied" : "Copy"}
      </Button>
      <span className="visually-hidden" aria-live="polite">
        {copied === "yes"
          ? "Copied"
          : copied === "no"
            ? "Could not copy; select the text instead"
            : ""}
      </span>
    </>
  );
}
