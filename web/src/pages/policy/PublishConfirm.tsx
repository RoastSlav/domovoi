/**
 * The last step of publishing: what exactly goes out, the password, and Publish. When the hub
 * refuses because the draft or the version in force changed meanwhile, it offers to review again.
 */
import { useId, useState } from "react";
import { ApiError, type Schemas } from "../../api/client";
import { Button } from "../../ui/kit";
import { Result } from "../incidents/Result";
import { usePolicyCommands } from "./queries";
import styles from "./Policy.module.css";

type Preview = Schemas["PreviewDto"];

/** Step 4. */
export function PublishConfirm({
  revision,
  preview,
  acknowledged,
  onBack,
  onReview,
  onPublished,
}: {
  revision: number;
  preview: Preview;
  acknowledged: string[];
  onBack: () => void;
  onReview: () => void;
  onPublished: (done: Schemas["PublishedDto"]) => void;
}) {
  const id = useId();
  const [password, setPassword] = useState("");
  const { publish } = usePolicyCommands();
  const stale = publish.error instanceof ApiError && publish.error.status === 409;
  const sim = preview.simulation;

  return (
    <form
      className={`${styles.step} ${styles.bandStep}`}
      role="group"
      aria-labelledby="step-publish"
      onSubmit={(event) => {
        event.preventDefault();
        publish.mutate(
          { revision, preview_hash: preview.preview_hash, acknowledged, password },
          { onSuccess: onPublished },
        );
      }}
    >
      <h2 id="step-publish" className={styles.stepTitle}>
        Publish
      </h2>
      <dl className={styles.facts}>
        <div>
          <dt>Rules</dt>
          <dd>
            The draft exactly as you reviewed it (revision {revision}); if it changes, you review
            again
          </dd>
        </div>
        <div>
          <dt>Acknowledged</dt>
          <dd>
            {acknowledged.length === 0
              ? "Nothing needed it"
              : `${acknowledged.length} ${acknowledged.length === 1 ? "finding" : "findings"}`}
          </dd>
        </div>
        {sim && sim.evaluated > 0 && (
          <div>
            <dt>Replay</dt>
            <dd>
              {sim.changed} of {sim.evaluated} recent decisions change
            </dd>
          </div>
        )}
        {preview.locked_changes.length > 0 && (
          <div>
            <dt>Locked</dt>
            <dd>
              {preview.locked_changes.length === 1
                ? "1 locked prohibition changes"
                : `${preview.locked_changes.length} locked prohibitions change`}
            </dd>
          </div>
        )}
      </dl>
      <div className={styles.band}>
        <div className={`${styles.field} ${styles.password}`}>
          <label htmlFor={`${id}-password`}>Your password</label>
          <input
            id={`${id}-password`}
            type="password"
            autoComplete="current-password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
          />
          <small>Publishing changes what Domovoi may do on its own.</small>
        </div>
        <div className={styles.stepBar}>
          <Button variant="link" onClick={onBack}>
            Back
          </Button>
          <Button
            type="submit"
            variant="primary"
            icon="send"
            disabledReason={
              publish.isPending ? "Publishing…" : password ? undefined : "Enter your password."
            }
          >
            Publish version {preview.base_number + 1}
          </Button>
        </div>
        <Result of={publish} success="Published." />
        {stale && (
          <div className={styles.stepBar}>
            <Button icon="refresh" onClick={onReview}>
              Review again
            </Button>
          </div>
        )}
      </div>
    </form>
  );
}
