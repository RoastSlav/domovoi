/**
 * Publishing the draft, step by step: what changes, what the review found, what the rules would
 * have decided, then the password. Publishing binds exactly the rules reviewed: if the draft or
 * the version in force changes meanwhile, the hub refuses and the flow starts the review again.
 */
import { useState } from "react";
import { Link, useNavigate } from "react-router";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Icon } from "../../ui/icons";
import { Button, Panel } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { StitchedTile } from "../../ui/Stitch";
import { Stepper } from "../../ui/Stepper";
import { usePolicyNames } from "./names";
import { PublishConfirm } from "./PublishConfirm";
import { ChangesStep, FindingsStep, ReplayStep } from "./PublishSteps";
import { useDraft, usePolicy, usePreview, useVersion } from "./queries";
import styles from "./Policy.module.css";

const STEPS = ["Changes", "Findings", "Replay", "Publish"] as const;

/** The publish flow. */
export function PublishPage() {
  const policy = usePolicy();
  const draft = useDraft();
  const activeNumber = policy.data?.active?.number ?? null;
  const active = useVersion(activeNumber);
  const { names } = usePolicyNames();
  const preview = usePreview(draft.data?.rules ?? null, null);
  const [step, setStep] = useState(0);
  const [acks, setAcks] = useState<ReadonlySet<string>>(new Set());
  const [published, setPublished] = useState<Schemas["PublishedDto"] | null>(null);
  const navigate = useNavigate();

  if (published) return <Published done={published} onOpen={(to) => void navigate(to)} />;

  const failed = [policy, draft, active, preview].find((q) => q.isError);
  if (failed) return <LoadError error={failed.error} onRetry={() => void failed.refetch()} />;
  if (!policy.data || draft.isPending || (activeNumber && !active.data))
    return <Loading label="Loading the draft" />;
  if (!draft.data)
    return (
      <Panel>
        <EmptyPanel
          title="No draft to publish"
          action={
            <Link className={styles.inlineLink} to="/policy">
              Back to Policy
            </Link>
          }
        >
          It may have been published or discarded already.
        </EmptyPanel>
      </Panel>
    );

  const d = draft.data;
  const zone = policy.data.time_window_zone;
  const again = () => {
    setStep(0);
    setAcks(new Set());
    void preview.refetch();
  };
  const ack = (key: string, on: boolean) => {
    const next = new Set(acks);
    if (on) next.add(key);
    else next.delete(key);
    setAcks(next);
  };

  return (
    <section className={styles.detail} aria-labelledby="flow-title">
      <Panel className={styles.header}>
        <Link to="/policy?tab=draft" className={styles.back}>
          <Icon name="back" />
          The draft
        </Link>
        <div className={styles.identity}>
          <StitchedTile tone="soft" label="Policy">
            <Icon name="policy" size={20} />
          </StitchedTile>
          <div className={styles.identityText}>
            <h1 id="flow-title" className={styles.title}>
              Publish version {(activeNumber ?? 0) + 1}
            </h1>
            <span className={styles.soft}>
              From the draft (revision {d.revision}) ·{" "}
              {activeNumber ? `replaces version ${activeNumber}` : "the first version"}
            </span>
          </div>
        </div>
        <div className={styles.flowSteps}>
          <Stepper steps={STEPS} current={step} />
        </div>
      </Panel>
      <Panel className={styles.flowPanel}>
        {!preview.data || preview.isFetching ? (
          <Loading label="Reviewing the draft" delay={300} />
        ) : (
          <Collapse open>
            <div key={step} className={styles.swap}>
              {step === 0 && (
                <ChangesStep
                  before={active.data?.rules ?? []}
                  after={d.rules}
                  preview={preview.data}
                  names={names}
                  zone={zone}
                  onNext={() => setStep(1)}
                />
              )}
              {step === 1 && (
                <FindingsStep
                  preview={preview.data}
                  acknowledged={acks}
                  onAcknowledge={ack}
                  onNext={() => setStep(2)}
                  onBack={() => setStep(0)}
                />
              )}
              {step === 2 && (
                <ReplayStep
                  preview={preview.data}
                  names={names}
                  onNext={() => setStep(3)}
                  onBack={() => setStep(1)}
                />
              )}
              {step === 3 && (
                <PublishConfirm
                  revision={d.revision}
                  preview={preview.data}
                  acknowledged={[...acks].filter((k) => preview.data?.blocking.includes(k))}
                  onBack={() => setStep(2)}
                  onReview={again}
                  onPublished={setPublished}
                />
              )}
            </div>
          </Collapse>
        )}
      </Panel>
    </section>
  );
}

/** After publishing: the new version is in force; where to look next. */
function Published({
  done,
  onOpen,
}: {
  done: Schemas["PublishedDto"];
  onOpen: (to: string) => void;
}) {
  return (
    <section className={styles.detail} aria-labelledby="done-title">
      <Panel className={styles.header}>
        <div className={styles.identity}>
          <StitchedTile tone="sage" label="Published">
            <Icon name="check" size={20} draw />
          </StitchedTile>
          <div className={styles.identityText}>
            <h1 id="done-title" className={styles.title}>
              Version {done.version.number} is in force
            </h1>
            <span className={styles.soft}>
              {done.version.rule_count} {done.version.rule_count === 1 ? "rule" : "rules"}
              {done.acknowledged.length > 0 &&
                `, ${done.acknowledged.length} ${done.acknowledged.length === 1 ? "finding" : "findings"} acknowledged`}
              . The hub decides by these rules from now on.
            </span>
          </div>
        </div>
        <div className={styles.flowSteps}>
          <Stepper steps={STEPS} current={STEPS.length} />
        </div>
        <div className={styles.stepBar}>
          <Button variant="primary" onClick={() => onOpen("/policy")}>
            See the rules
          </Button>
          <Button variant="link" onClick={() => onOpen("/policy?tab=history")}>
            History
          </Button>
        </div>
      </Panel>
    </section>
  );
}
