/**
 * The first three steps of publishing: what changes against the version in force, what the
 * hub's review found (and acknowledging what must be), and what the rules would have decided
 * differently over recently recorded decisions.
 */
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Checkbox } from "../../ui/fields";
import { Icon } from "../../ui/icons";
import { Button } from "../../ui/kit";
import { Result } from "../incidents/Result";
import { usePolicyCommands, type Rule } from "./queries";
import { ReplayItems, ReplaySummary } from "./Replay";
import { RuleColumns, RuleLine } from "./RuleLine";
import { findingWord, lockChangeWord } from "./tone";
import { diffRules, outcomeWords, type Names } from "./words";
import styles from "./Policy.module.css";

type Preview = Schemas["PreviewDto"];

/** Back and next, at the foot of a step. */
export function StepBar({
  next,
  onNext,
  onBack,
  blocked,
}: {
  next: string;
  onNext: () => void;
  onBack?: () => void;
  blocked?: string;
}) {
  return (
    <div className={styles.stepBar}>
      <Button variant="primary" onClick={onNext} disabledReason={blocked}>
        {next}
      </Button>
      {onBack && (
        <Button variant="link" onClick={onBack}>
          Back
        </Button>
      )}
    </div>
  );
}

/** Step 1: every new, changed and removed rule, and the locked prohibitions touched. */
export function ChangesStep({
  before,
  after,
  preview,
  names,
  zone,
  onNext,
}: {
  before: Rule[];
  after: Rule[];
  preview: Preview;
  names: Names;
  zone: string;
  onNext: () => void;
}) {
  const diff = diffRules(before, after);
  const problems = preview.validation;
  return (
    <div className={styles.step} role="group" aria-labelledby="step-changes">
      <h2 id="step-changes" className={styles.stepTitle}>
        What changes
      </h2>
      <RuleColumns />
      <ul className={styles.lines} aria-label="Changed rules">
        {diff.added.map((r) => (
          <li key={r.id}>
            <RuleLine rule={r} names={names} zone={zone} mark="added" />
          </li>
        ))}
        {diff.changed.map((c) => (
          <li key={c.after.id}>
            <RuleLine rule={c.after} names={names} zone={zone} mark="changed" />
          </li>
        ))}
        {diff.removed.map((r) => (
          <li key={r.id} className={styles.removed}>
            <RuleLine rule={r} names={names} zone={zone} mark="removed" />
          </li>
        ))}
      </ul>
      {preview.locked_changes.length > 0 && (
        <p className={styles.warnLine}>
          <Icon name="lock" />
          <span>
            Locked prohibitions:{" "}
            {preview.locked_changes
              .map((c) => `${c.rule} (${lockChangeWord(c.change)})`)
              .join(", ")}
            .
          </span>
        </p>
      )}
      {problems.length > 0 && (
        <div className={styles.problems} role="alert">
          <p className={styles.hangTitle}>Fix these in the draft first</p>
          <ul>
            {problems.map((p, i) => (
              <li key={i}>
                {p.rule ? (
                  <>
                    <span className={styles.mono}>{p.rule}</span>:{" "}
                  </>
                ) : null}
                {p.message}
              </li>
            ))}
          </ul>
          <Link to="/policy?tab=draft" className={styles.inlineLink}>
            Back to the draft
          </Link>
        </div>
      )}
      <StepBar
        next="Continue to the review"
        onNext={onNext}
        blocked={problems.length ? "Fix the problems in the draft first." : undefined}
      />
    </div>
  );
}

/** Step 2: the review's findings, worst first; the blocking ones need a tick each. */
export function FindingsStep({
  preview,
  acknowledged,
  onAcknowledge,
  onNext,
  onBack,
}: {
  preview: Preview;
  acknowledged: ReadonlySet<string>;
  onAcknowledge: (key: string, on: boolean) => void;
  onNext: () => void;
  onBack: () => void;
}) {
  const findings = preview.report?.findings ?? [];
  const missing = preview.blocking.filter((k) => !acknowledged.has(k)).length;
  return (
    <div className={styles.step} role="group" aria-labelledby="step-findings">
      <h2 id="step-findings" className={styles.stepTitle}>
        What the review found
      </h2>
      {findings.length === 0 ? (
        <p className={styles.good}>
          <Icon name="ok" draw /> No conflicts: every rule decides on its own ground.
        </p>
      ) : (
        <ul className={styles.findings}>
          {findings.map((f) => (
            <li key={f.key} data-tone={f.requires_acknowledgement ? "ochre" : undefined}>
              <p>
                <b>{findingWord(f.kind)}</b>{" "}
                <span className={styles.mono}>
                  {f.first}
                  {f.second && f.second !== f.first ? `, ${f.second}` : ""}
                </span>
                {f.shadow && <span className={styles.meta}> · trial rule</span>}
              </p>
              <p className={styles.soft}>{f.note}</p>
              {f.requires_acknowledgement ? (
                <Checkbox
                  checked={acknowledged.has(f.key)}
                  onChange={(on) => onAcknowledge(f.key, on)}
                  description={
                    f.resolution ? `It comes out as: ${outcomeWords(f.resolution)}.` : undefined
                  }
                >
                  I understand and want to publish anyway
                </Checkbox>
              ) : (
                f.resolution && (
                  <p className={styles.meta}>It comes out as: {outcomeWords(f.resolution)}.</p>
                )
              )}
            </li>
          ))}
        </ul>
      )}
      <StepBar
        next="Continue to the replay"
        onNext={onNext}
        onBack={onBack}
        blocked={
          missing
            ? `Tick the ${missing === 1 ? "finding" : `${missing} findings`} that need you.`
            : undefined
        }
      />
    </div>
  );
}

/** Step 3: the replay's counts, and on request the decisions that change. */
export function ReplayStep({
  preview,
  names,
  onNext,
  onBack,
}: {
  preview: Preview;
  names: Names;
  onNext: () => void;
  onBack: () => void;
}) {
  const { simulate } = usePolicyCommands();
  const sim = preview.simulation;
  return (
    <div className={styles.step} role="group" aria-labelledby="step-replay">
      <h2 id="step-replay" className={styles.stepTitle}>
        What it would have decided
      </h2>
      {sim ? (
        <ReplaySummary summary={sim} />
      ) : (
        <p className={styles.soft}>The replay did not run.</p>
      )}
      {sim && sim.changed > 0 && !simulate.data && (
        <div>
          <Button
            icon="timeline"
            disabledReason={simulate.isPending ? "Replaying…" : undefined}
            onClick={() => simulate.mutate({ rules: { source: "draft" }, limit: 200 })}
          >
            Show which
          </Button>
        </div>
      )}
      {simulate.isError && <Result of={simulate} success="" />}
      <div className={styles.bleed}>
        <Collapse open={simulate.isSuccess}>
          <div className={styles.bleedIn}>
            {simulate.data && <ReplayItems items={simulate.data.items} names={names} />}
          </div>
        </Collapse>
      </div>
      <StepBar next="Continue to publish" onNext={onNext} onBack={onBack} />
    </div>
  );
}
