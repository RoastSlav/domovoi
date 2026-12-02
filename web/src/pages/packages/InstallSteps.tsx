/** The first two steps of an install: which hosts, and what the hub plans to do on each. */
import type { UseQueryResult } from "@tanstack/react-query";
import type { Schemas } from "../../api/client";
import { Checkbox } from "../../ui/fields";
import { Icon } from "../../ui/icons";
import { Button, Tag } from "../../ui/kit";
import { LoadError, Loading } from "../../ui/states";
import { capabilityLook } from "../hosts/tone";
import { copyLook } from "./tone";
import styles from "./Packages.module.css";

/** At most this many hosts in one job (the hub's limit). */
export const MAX_HOSTS = 16;

type Host = Schemas["HostDto"];
type Plan = Schemas["InstallPlanDto"];

/** Step 1: tick the hosts; offline ones may be chosen and wait for the approval window. */
export function HostsStep({
  kind,
  hosts,
  having,
  picked,
  onPick,
  onNext,
}: {
  kind: "install" | "uninstall";
  hosts: Host[];
  having: string[];
  picked: string[];
  onPick: (ids: string[]) => void;
  onNext: () => void;
}) {
  const enrolled = hosts.filter((h) => h.agent_enrolled);
  const toggle = (id: string, on: boolean) =>
    onPick(on ? [...picked, id] : picked.filter((p) => p !== id));
  const missing =
    picked.length === 0
      ? "Choose at least one host."
      : picked.length > MAX_HOSTS
        ? `One job takes at most ${MAX_HOSTS} hosts.`
        : undefined;
  return (
    <div className={styles.step} role="group" aria-labelledby="step-hosts">
      <h2 id="step-hosts" className={styles.stepTitle}>
        {kind === "install" ? "Which hosts get it?" : "Which hosts lose it?"}
      </h2>
      {enrolled.length === 0 ? (
        <p className={styles.soft}>No host has an agent yet.</p>
      ) : (
        <ul className={styles.hostPicks}>
          {enrolled.map((h) => (
            <li key={h.id} className={picked.includes(h.id) ? styles.picked : undefined}>
              <Checkbox
                checked={picked.includes(h.id)}
                onChange={(on) => toggle(h.id, on)}
                description={[
                  h.connected ? "Online" : "Offline: waits until the approval runs out",
                  having.includes(h.id) ? "has this package" : null,
                ]
                  .filter(Boolean)
                  .join(" · ")}
              >
                {h.name}
              </Checkbox>
            </li>
          ))}
        </ul>
      )}
      <div className={styles.formActions}>
        <Button variant="primary" onClick={onNext} disabledReason={missing}>
          Review the plan
        </Button>
      </div>
    </div>
  );
}

/** One host's line of the plan. */
function PlanRow({ target }: { target: Schemas["PlanTargetDto"] }) {
  const look = capabilityLook(target.availability);
  const had = target.installed ? copyLook(target.installed.status) : null;
  return (
    <li className={styles.planRow} data-tone={look.tone}>
      <span className={styles.copyTitle}>{target.host_name}</span>
      <span className={styles.tags}>
        <Tag tone={look.tone} icon={look.icon}>
          {look.label}
        </Tag>
        {had && target.installed && (
          <Tag tone="soft" icon={had.icon} outline>
            Has {target.installed.version}
          </Tag>
        )}
      </span>
      {target.availability !== "available" && (
        <span className={styles.soft}>{target.availability_text}</span>
      )}
      {target.warnings.map((w) => (
        <span key={w} className={styles.warnLine}>
          <Icon name="alert" />
          {w}
        </span>
      ))}
    </li>
  );
}

/** Step 2: the hub's plan, read again whenever this step opens. */
export function PlanStep({
  plan,
  onBack,
  onNext,
}: {
  plan: UseQueryResult<Plan>;
  onBack: () => void;
  onNext: () => void;
}) {
  if (plan.isPending) return <Loading label="Asking the hub for the plan" />;
  if (plan.isError) return <LoadError error={plan.error} onRetry={() => void plan.refetch()} />;
  const p = plan.data;
  const ready = p.targets.filter((t) => t.availability === "available").length;
  return (
    <div className={styles.step} role="group" aria-labelledby="step-plan">
      <h2 id="step-plan" className={styles.stepTitle}>
        What happens on each host
      </h2>
      <ul className={styles.copies}>
        {p.targets.map((t) => (
          <PlanRow key={t.host_id} target={t} />
        ))}
      </ul>
      {ready < p.targets.length && (
        <p className={styles.warnLine}>
          <Icon name="alert" />
          {p.targets.length - ready} of {p.targets.length} cannot take it now; they will be marked
          not run unless that changes before the approval runs out.
        </p>
      )}
      <p className={styles.soft}>
        Plan <code className={styles.mono}>{p.job_plan_hash.slice(0, 8)}</code>: approving binds
        exactly this plan. If anything changes before you approve, the hub asks you to look again.
      </p>
      <div className={styles.formActions}>
        <Button variant="primary" onClick={onNext}>
          Continue to approve
        </Button>
        <Button variant="link" onClick={onBack}>
          Back
        </Button>
      </div>
    </div>
  );
}
