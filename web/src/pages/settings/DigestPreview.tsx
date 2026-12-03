/**
 * What the next digest says, opened in place, and sending it now. The preview is built from the
 * saved settings and 14 days of history; sending now does not move the scheduled digest.
 */
import { useState } from "react";
import { Collapse } from "../../ui/Collapse";
import { Button, StatusText } from "../../ui/kit";
import { Markdown } from "../../ui/Markdown";
import { describeError, LoadError, Loading } from "../../ui/states";
import { relative } from "../incidents/Time";
import { useDigestPreview, useSendDigest } from "./queries";
import styles from "./Settings.module.css";

/** The digest row and its preview. */
export function DigestPreview() {
  const [open, setOpen] = useState(false);
  const preview = useDigestPreview(open);
  const send = useSendDigest();
  const next = preview.data?.next_send_at;
  return (
    <div className={styles.testRow}>
      <div className={styles.testActions}>
        <Button icon="digest" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
          {open ? "Hide the preview" : "Preview the digest"}
        </Button>
        <Button
          variant="link"
          onClick={() => send.mutate()}
          disabledReason={send.isPending ? "Sending…" : undefined}
        >
          Send it now
        </Button>
        <span role="status" className={styles.testResult}>
          {send.isError && (
            <span className={styles.shake}>
              <StatusText tone="red" icon="alert">
                {describeError(send.error)}
              </StatusText>
            </span>
          )}
          {send.isSuccess && (
            <span key={send.submittedAt} className={styles.riseIn}>
              <StatusText tone="sage" icon="ok">
                Sent. Tomorrow's digest still goes out as planned.
              </StatusText>
            </span>
          )}
        </span>
      </div>
      <Collapse open={open}>
        <div className={styles.preview}>
          {preview.isError ? (
            <LoadError error={preview.error} onRetry={() => void preview.refetch()} />
          ) : !preview.data ? (
            <Loading label="Writing the digest" delay={300} />
          ) : (
            <>
              <p className={styles.soft}>
                {next
                  ? `Next sent ${relative(next)}, from the saved settings.`
                  : "The daily digest is off; this is what it would say."}
              </p>
              <Markdown text={preview.data.markdown} document />
            </>
          )}
        </div>
      </Collapse>
    </div>
  );
}
