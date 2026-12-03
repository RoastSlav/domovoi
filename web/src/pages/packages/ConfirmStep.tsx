/**
 * Step 3: the approval itself. It names exactly what is approved (package, signer, hosts, plan)
 * and how long the approval lasts, and closes with a decision band: the package name typed and
 * the password on the left, Approve at the right. This is the only place a job is approved.
 */
import { useState, type FormEvent } from "react";
import { ApiError, type Schemas } from "../../api/client";
import { Button, HostName } from "../../ui/kit";
import { Result } from "../incidents/Result";
import { ConfirmFields, EMPTY, confirmMissing, type Entered } from "./ConfirmFields";
import { signerWord } from "./PackageTable";
import { usePackageCommands, usePackagesStatus } from "./queries";
import styles from "./Packages.module.css";

type Plan = Schemas["InstallPlanDto"];

/** The approval window in words, such as "10 minutes". */
function windowWords(secs: number | undefined): string {
  if (!secs) return "the approval window";
  const minutes = Math.round(secs / 60);
  return minutes === 1 ? "1 minute" : `${minutes} minutes`;
}

/** The approve step. */
export function ConfirmStep({
  kind,
  plan,
  onBack,
  onReplan,
  onCreated,
}: {
  kind: "install" | "uninstall";
  plan: Plan;
  onBack: () => void;
  onReplan: () => void;
  onCreated: (jobId: string) => void;
}) {
  const { create } = usePackageCommands();
  const status = usePackagesStatus();
  const [entered, setEntered] = useState<Entered>(EMPTY);
  const missing = confirmMissing(plan.name, entered);
  const changed = create.error instanceof ApiError && create.error.code === "plan_changed";
  const hosts = plan.targets.length;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (missing) return;
    create.mutate(
      {
        kind,
        name: plan.name,
        version: plan.version,
        host_ids: plan.targets.map((t) => t.host_id),
        plan_hash: plan.job_plan_hash,
        confirm_text: entered.typed,
        password: entered.password,
      },
      { onSuccess: (job) => onCreated(job.id) },
    );
  };

  return (
    <form
      className={`${styles.step} ${styles.approveStep}`}
      onSubmit={submit}
      aria-labelledby="step-approve"
    >
      <h2 id="step-approve" className={styles.stepTitle}>
        Approve {kind === "install" ? "the install" : "the uninstall"}
      </h2>
      <dl className={styles.approved}>
        <div>
          <dt>Package</dt>
          <dd>
            {plan.name} {plan.version}
          </dd>
        </div>
        {kind === "install" && (
          <div>
            <dt>Signed by</dt>
            <dd>{signerWord(plan)}</dd>
          </div>
        )}
        <div>
          <dt>{hosts === 1 ? "Host" : `${hosts} hosts`}</dt>
          <dd className={styles.tags}>
            {plan.targets.map((t) => (
              <HostName key={t.host_id}>{t.host_name}</HostName>
            ))}
          </dd>
        </div>
        <div>
          <dt>Plan</dt>
          <dd className={styles.mono}>{plan.job_plan_hash.slice(0, 8)}</dd>
        </div>
        <div>
          <dt>Lasts</dt>
          <dd>
            {windowWords(status.data?.approval_window_secs)}; a host that has not started by then is
            not run
          </dd>
        </div>
      </dl>
      {kind === "install" && (
        <p className={styles.soft}>
          Installing never switches the package's skills on; that is a separate decision on each
          host. Each host checks the signature against its own keys.
        </p>
      )}
      <div className={styles.band}>
        <ConfirmFields
          name={plan.name}
          entered={entered}
          onChange={setEntered}
          why="A package job is approved with your password, every time."
        />
        <div className={styles.bandActions}>
          <Button variant="link" onClick={onBack}>
            Back
          </Button>
          <Button
            type="submit"
            variant="primary"
            icon="approval"
            disabledReason={create.isPending ? "Approving…" : missing}
          >
            Approve
          </Button>
        </div>
        <Result of={create} success="Approved." />
        {changed && (
          <div className={styles.formActions}>
            <Button onClick={onReplan}>Review the new plan</Button>
          </div>
        )}
      </div>
    </form>
  );
}
