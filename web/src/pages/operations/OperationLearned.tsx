/**
 * What an operation learned (problem, cause and fix, editable once it has finished) and earlier
 * operations like it. Both are history: neither counts toward any approval now.
 */
import { useState, type FormEvent } from "react";
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Icon } from "../../ui/icons";
import { Button, Panel, SectionHeading, StatusText, Tag } from "../../ui/kit";
import { StitchedTile } from "../../ui/Stitch";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { Result } from "../incidents/Result";
import { Time } from "../incidents/Time";
import { useOperationCommands, useSimilar, useSummary } from "./queries";
import { operationLook } from "./tone";
import learn from "./Learned.module.css";
import styles from "./OperationPage.module.css";

const FIELDS = [
  { field: "problem", label: "Problem", icon: "alert", tone: "ochre" },
  { field: "cause", label: "Cause", icon: "question", tone: "blue" },
  { field: "fix", label: "Fix", icon: "ok", tone: "sage" },
] as const;

type Field = Schemas["SummaryFieldDto"];

/** Who wrote a field, as a tag: the model's draft waits for you; yours and Domovoi's stand. */
function sourceTag(source: string) {
  if (source === "model") {
    return (
      <Tag tone="ochre" icon="note" outline>
        Model's draft
      </Tag>
    );
  }
  if (source === "user") {
    return (
      <Tag tone="sage" icon="personCheck" outline>
        Confirmed by you
      </Tag>
    );
  }
  return (
    <Tag tone="soft" icon="info" outline>
      Written by Domovoi
    </Tag>
  );
}

function SummaryField({
  operationId,
  info,
  current,
}: {
  operationId: string;
  info: (typeof FIELDS)[number];
  current: Field | undefined;
}) {
  const { editSummary } = useOperationCommands(operationId);
  const value = typeof current?.value === "string" ? current.value : "";
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState(value);
  const missing = text.trim().length === 0 ? "Write something first." : undefined;
  const save = (next: string) =>
    editSummary.mutate(
      { field: info.field, body: { value: next, expected_revision: current?.revision ?? 0 } },
      { onSuccess: () => setEditing(false) },
    );
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!missing) save(text.trim());
  };
  const draft = current?.source === "model";

  return (
    <li className={learn.step} data-draft={draft || undefined}>
      <StitchedTile tone={info.tone} label={info.label}>
        <Icon name={info.icon} size={16} />
      </StitchedTile>
      <div className={learn.body}>
        <div className={learn.head}>
          <h3>{info.label}</h3>
          {current && (
            <span key={current.source} className="pop">
              {sourceTag(current.source)}
            </span>
          )}
          {current && (
            <small>
              <Time at={current.created_at} />
            </small>
          )}
          {current?.editable && (
            // Kept in place (only hidden) while editing, so the row keeps its height.
            <span className={learn.actions} data-hidden={editing || undefined} inert={editing}>
              {draft && value && (
                <Button
                  icon="check"
                  onClick={() => save(value)}
                  disabledReason={editSummary.isPending ? "Saving…" : undefined}
                >
                  Confirm
                </Button>
              )}
              <Button
                variant="link"
                onClick={() => {
                  setText(value);
                  setEditing(true);
                }}
              >
                {draft ? "Correct…" : "Edit…"}
              </Button>
            </span>
          )}
        </div>
        {/* The text and its editor glide into each other's place. */}
        <Collapse open={!editing}>
          <p className={learn.text}>
            {value || <span className={learn.soft}>Not written yet.</span>}
          </p>
        </Collapse>
        <Collapse open={editing}>
          <form
            onSubmit={submit}
            className={learn.form}
            aria-label={`Edit the ${info.label.toLowerCase()}`}
          >
            <textarea
              rows={2}
              maxLength={1000}
              value={text}
              autoFocus
              onChange={(e) => setText(e.target.value)}
            />
            <div className={learn.formActions}>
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
        </Collapse>
        <Result of={editSummary} success="Saved." />
      </div>
    </li>
  );
}

/** The problem, cause and fix once the operation has finished, as a short story to confirm. */
export function SummarySection({
  operationId,
  finished,
}: {
  operationId: string;
  finished: boolean;
}) {
  const summary = useSummary(operationId, finished);
  if (!finished) return null;
  const drafts = summary.data?.fields.filter((f) => f.source === "model" && f.editable).length ?? 0;
  return (
    <section aria-labelledby="learned-title">
      <SectionHeading
        id="learned-title"
        note={
          drafts
            ? `${drafts} to confirm · history, not authorization`
            : "history, not authorization"
        }
      >
        What it learned
      </SectionHeading>
      <Panel className={learn.panel}>
        {summary.isPending ? (
          <Loading label="Reading the summary" />
        ) : summary.isError ? (
          <LoadError error={summary.error} onRetry={() => void summary.refetch()} />
        ) : summary.data.state === "not_ready" ? (
          <EmptyState>The summary is written when the operation finishes.</EmptyState>
        ) : (
          <ol className={learn.story}>
            {FIELDS.map((info) => (
              <SummaryField
                key={info.field}
                operationId={operationId}
                info={info}
                current={summary.data.fields.find((f) => f.field === info.field)}
              />
            ))}
          </ol>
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
