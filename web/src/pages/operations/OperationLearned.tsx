/**
 * What an operation learned (problem, cause and fix, editable once it has finished) and earlier
 * operations like it. Both are history: neither counts toward any approval now.
 */
import { useState, type FormEvent } from "react";
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Button, Panel, SectionHeading, StatusText } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { Result } from "../incidents/Result";
import { Time } from "../incidents/Time";
import { useOperationCommands, useSimilar, useSummary } from "./queries";
import { operationLook } from "./tone";
import styles from "./OperationPage.module.css";

const FIELDS = [
  { field: "problem", label: "Problem" },
  { field: "cause", label: "Cause" },
  { field: "fix", label: "Fix" },
] as const;

const SOURCES: Record<string, string> = {
  code: "Domovoi",
  model: "The model's draft",
  user: "You",
};

type Field = Schemas["SummaryFieldDto"];

function SummaryField({
  operationId,
  label,
  field,
  current,
}: {
  operationId: string;
  label: string;
  field: string;
  current: Field | undefined;
}) {
  const { editSummary } = useOperationCommands(operationId);
  const value = typeof current?.value === "string" ? current.value : "";
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState(value);
  const missing = text.trim().length === 0 ? "Write something first." : undefined;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (missing) return;
    editSummary.mutate(
      { field, body: { value: text.trim(), expected_revision: current?.revision ?? 0 } },
      { onSuccess: () => setEditing(false) },
    );
  };

  return (
    <div className={styles.learnedRow}>
      <dt>{label}</dt>
      <dd>
        {editing ? (
          <form
            onSubmit={submit}
            className={styles.learnedForm}
            aria-label={`Edit the ${label.toLowerCase()}`}
          >
            <textarea
              rows={2}
              maxLength={1000}
              value={text}
              onChange={(e) => setText(e.target.value)}
            />
            <div className={styles.formActions}>
              <Button
                type="submit"
                variant="primary"
                disabledReason={editSummary.isPending ? "Saving…" : missing}
              >
                Save
              </Button>
              <Button variant="link" onClick={() => setEditing(false)}>
                Cancel
              </Button>
            </div>
          </form>
        ) : (
          <>
            <p>{value || <span className={styles.soft}>Not written yet.</span>}</p>
            {current && (
              <small className={styles.soft}>
                {SOURCES[current.source] ?? current.source}, <Time at={current.created_at} />
              </small>
            )}
            {current?.editable && (
              <Button
                variant="link"
                onClick={() => {
                  setText(value);
                  setEditing(true);
                }}
              >
                {current.source === "model" ? "Confirm or correct" : "Edit"}
              </Button>
            )}
          </>
        )}
        <Result of={editSummary} success="Saved." />
      </dd>
    </div>
  );
}

/** The problem, cause and fix once the operation has finished. */
export function SummarySection({
  operationId,
  finished,
}: {
  operationId: string;
  finished: boolean;
}) {
  const summary = useSummary(operationId, finished);
  if (!finished) return null;
  return (
    <section aria-labelledby="learned-title">
      <SectionHeading id="learned-title" note="history, not authorization">
        What it learned
      </SectionHeading>
      <Panel className={styles.learned}>
        {summary.isPending ? (
          <Loading label="Reading the summary" />
        ) : summary.isError ? (
          <LoadError error={summary.error} onRetry={() => void summary.refetch()} />
        ) : summary.data.state === "not_ready" ? (
          <EmptyState>The summary is written when the operation finishes.</EmptyState>
        ) : (
          <dl>
            {FIELDS.map(({ field, label }) => (
              <SummaryField
                key={field}
                operationId={operationId}
                field={field}
                label={label}
                current={summary.data.fields.find((f) => f.field === field)}
              />
            ))}
          </dl>
        )}
      </Panel>
    </section>
  );
}

const REASONS: Record<string, string> = {
  same_check: "same check",
  same_target: "same target",
  same_contract: "same action",
  similar_words: "similar words",
};

/** Earlier operations like this one, each marked as history. */
export function SimilarSection({ operationId }: { operationId: string }) {
  const similar = useSimilar(operationId);
  return (
    <section aria-labelledby="similar-title">
      <SectionHeading id="similar-title" note="history, not authorization">
        Similar past operations
      </SectionHeading>
      <Panel className={styles.learned}>
        {similar.isPending ? (
          <Loading label="Looking for similar work" />
        ) : similar.isError ? (
          <LoadError error={similar.error} onRetry={() => void similar.refetch()} />
        ) : similar.data.items.length === 0 ? (
          <EmptyState>Nothing like this has been done before.</EmptyState>
        ) : (
          <ul className={styles.similar}>
            {similar.data.items.map(({ operation, reasons }) => {
              const look = operationLook(operation.outcome);
              return (
                <li key={operation.operation_id}>
                  <Link to={`/operations/${operation.operation_id}`} className={styles.inlineLink}>
                    {operation.goal}
                  </Link>
                  <span className={styles.actionMeta}>
                    <StatusText tone={look.tone} icon={look.icon}>
                      {look.label}
                    </StatusText>
                    <span className={styles.soft}>
                      {operation.verified ? "fix verified" : "not verified"} ·{" "}
                      <Time at={operation.ended_at} />
                    </span>
                  </span>
                  <small className={styles.soft}>
                    Matched on {reasons.map((r) => REASONS[r.code] ?? r.code).join(", ")}
                  </small>
                </li>
              );
            })}
          </ul>
        )}
      </Panel>
    </section>
  );
}
