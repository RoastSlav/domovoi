/**
 * The draft: where rules change before they count. It says what it is based on and how it
 * differs, marks each new or changed rule, keeps removed ones at the bottom to put back, and
 * leads to the guided publish. Without a draft it offers to start one from the active version.
 */
import { useState } from "react";
import { useNavigate } from "react-router";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Button, Panel, SectionHeading, Tag } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { Result } from "../incidents/Result";
import { Time } from "../incidents/Time";
import { DiscardDraft, RemoveRule } from "./DraftActions";
import { useSaveRules } from "./draftSave";
import type { Action } from "./names";
import { useDraft, useVersion, type Rule } from "./queries";
import { RuleLine, type Mark } from "./RuleLine";
import { RuleList } from "./RuleList";
import { RuleModal } from "./RuleModal";
import { actorWords, changeWords, diffRules, type Names } from "./words";
import styles from "./Policy.module.css";

type Overview = Schemas["PolicyOverviewDto"];
type Host = Schemas["HostDto"];

/** The tab. */
export function DraftTab({
  overview,
  names,
  hosts,
  actions,
}: {
  overview: Overview;
  names: Names;
  hosts: readonly Host[];
  actions: readonly Action[];
}) {
  const draft = useDraft();
  const activeNumber = overview.active?.number ?? null;
  const active = useVersion(activeNumber);
  const save = useSaveRules();
  const [editing, setEditing] = useState<Rule | "new" | null>(null);
  const [said, setSaid] = useState<string | null>(null);
  const navigate = useNavigate();
  const zone = overview.time_window_zone;

  if (draft.isError) return <LoadError error={draft.error} onRetry={() => void draft.refetch()} />;
  if (active.isError)
    return <LoadError error={active.error} onRetry={() => void active.refetch()} />;
  if (draft.isPending || (activeNumber && active.isPending))
    return <Loading label="Loading the draft" delay={300} />;

  const before = active.data?.rules ?? [];
  if (draft.data === null) {
    return (
      <Panel>
        <EmptyPanel
          title="No draft"
          action={
            <Button
              variant="primary"
              icon="note"
              disabledReason={save.isPending ? "Starting…" : undefined}
              onClick={() => save.mutate({ rules: before, base: null })}
            >
              {activeNumber ? `Start from version ${activeNumber}` : "Start a draft"}
            </Button>
          }
        >
          Rules change in a draft first.{" "}
          {activeNumber
            ? `Until you publish, the hub keeps doing what version ${activeNumber} says.`
            : "Until you publish one, every change waits for your approval."}
        </EmptyPanel>
        <Result of={save} success="Draft started." />
      </Panel>
    );
  }

  const d = draft.data;
  const diff = diffRules(before, d.rules);
  // With nothing published, every rule is new: marking each says nothing.
  const marks = new Map<string, Mark>(
    !activeNumber
      ? []
      : [
          ...diff.added.map((r) => [r.id, "added"] as const),
          ...diff.changed.map((c) => [c.after.id, "changed"] as const),
        ],
  );
  const count = diff.added.length + diff.changed.length + diff.removed.length;
  const stale = (d.based_on ?? null) !== activeNumber;
  const remove = (rule: Rule, password?: string) =>
    save.mutate(
      { rules: d.rules.filter((r) => r.id !== rule.id), base: d.revision, password },
      { onSuccess: () => setSaid(`Removed ${rule.id} from the draft.`) },
    );
  const putBack = (rule: Rule) =>
    save.mutate(
      { rules: [...d.rules, rule], base: d.revision },
      { onSuccess: () => setSaid(`Put ${rule.id} back.`) },
    );

  return (
    <>
      <div className={styles.sectionBar}>
        <SectionHeading
          id="draft-title"
          note={
            <>
              {d.based_on ? `from version ${d.based_on} · ` : ""}saved <Time at={d.updated_at} /> by{" "}
              {actorWords(d.updated_by)} · {changeWords(diff)}
            </>
          }
        >
          The draft
        </SectionHeading>
        <div className={`${styles.actions} ${styles.barActions}`}>
          <Button icon="note" onClick={() => setEditing("new")}>
            Add rule
          </Button>
          <DiscardDraft revision={d.revision} />
          <Button
            variant="primary"
            icon="chevron"
            disabledReason={
              stale
                ? "Save the draft again first."
                : count === 0
                  ? `Nothing differs from version ${activeNumber ?? 0} yet.`
                  : undefined
            }
            onClick={() => void navigate("/policy/publish")}
          >
            Review and publish
          </Button>
        </div>
      </div>
      {stale && (
        <Panel className={styles.strip} role="note">
          <div className={styles.stripLine} data-tone="ochre">
            <Tag tone="ochre" icon="alert">
              Behind
            </Tag>
            <span className={styles.stripText}>
              Version {activeNumber} was published after this draft started. Save it again to build
              on version {activeNumber}, then review it.
            </span>
            <Button size="small" onClick={() => save.mutate({ rules: d.rules, base: d.revision })}>
              Save again
            </Button>
          </div>
        </Panel>
      )}
      <Result
        of={save.isError ? save : { isSuccess: said !== null, isError: false, error: null }}
        success={said ?? ""}
      />

      {d.rules.length === 0 && diff.removed.length === 0 ? (
        <Panel>
          <EmptyPanel
            title="No rules yet"
            action={
              <Button variant="primary" icon="note" onClick={() => setEditing("new")}>
                Add rule
              </Button>
            }
          >
            With no rules, reading is allowed and every change asks you.
          </EmptyPanel>
        </Panel>
      ) : (
        <RuleList
          label={`Rules in revision ${d.revision}`}
          busy={save.isPending}
          rules={d.rules}
          names={names}
          hosts={hosts}
          zone={zone}
          marks={marks}
          actions={(rule) => (
            <DraftRowActions rule={rule} onEdit={() => setEditing(rule)} onRemove={remove} />
          )}
          footer={
            <Collapse open={diff.removed.length > 0}>
              <section className={styles.group} aria-label="Removed in this draft">
                <p className={styles.subhead}>Removed in this draft</p>
                <ul className={styles.lines}>
                  {diff.removed.map((rule) => (
                    <li key={rule.id} className={styles.removed} data-flip={rule.id}>
                      <RuleLine
                        rule={rule}
                        names={names}
                        zone={zone}
                        mark="removed"
                        actions={
                          <Button size="small" icon="back" onClick={() => putBack(rule)}>
                            Put back
                          </Button>
                        }
                      />
                    </li>
                  ))}
                </ul>
              </section>
            </Collapse>
          }
        />
      )}

      <RuleModal
        open={editing !== null}
        editing={editing === "new" ? null : editing}
        draft={d}
        names={names}
        hosts={hosts}
        actions={actions}
        zone={zone}
        onClose={() => setEditing(null)}
        onSaved={setSaid}
      />
    </>
  );
}

/** Edit and Remove on a draft rule; removing a locked one asks for the password. */
function DraftRowActions({
  rule,
  onEdit,
  onRemove,
}: {
  rule: Rule;
  onEdit: () => void;
  onRemove: (rule: Rule, password?: string) => void;
}) {
  return (
    <>
      <Button size="small" icon="note" onClick={onEdit}>
        Edit
      </Button>
      <RemoveRule rule={rule} onRemove={onRemove} />
    </>
  );
}
