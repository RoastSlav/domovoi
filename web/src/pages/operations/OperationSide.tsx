/** The side of an operation: how much of each budget it used, and every action and who allowed it. */
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { HostName, Panel, RowButton, SectionHeading, StatusText } from "../../ui/kit";
import { Meter } from "../../ui/Meter";
import { StitchedTile } from "../../ui/Stitch";
import { EmptyState } from "../../ui/states";
import { duration } from "./OperationHeader";
import { budgetWord, contractName, executionLook, sentenceCase } from "./tone";
import styles from "./OperationPage.module.css";

type Budgets = Schemas["BudgetsDto"];
type Execution = Schemas["ExecutionDto"];

const ROWS = [
  { used: "model_turns", limit: "model_turns" },
  { used: "evidence_requests", limit: "evidence_requests" },
  { used: "executions", limit: "executions" },
  { used: "tokens", limit: "tokens" },
  { used: "wall_seconds", limit: "wall_seconds" },
  { used: "cost_micros", limit: "cost_micros" },
] as const;

function amount(kind: string, value: number): string {
  if (kind === "wall_seconds") return duration(value);
  if (kind === "cost_micros") {
    const dollars = value / 1_000_000;
    return `$${dollars < 1 ? dollars.toFixed(4) : dollars.toFixed(2)}`;
  }
  return value.toLocaleString();
}

/** Each budget with its use and limit; limits that are not set say so. */
export function BudgetsPanel({ budgets }: { budgets: Budgets }) {
  return (
    <section aria-labelledby="budgets-title">
      <SectionHeading id="budgets-title">Budgets</SectionHeading>
      <Panel className={styles.sidePanel}>
        <dl className={styles.budgets}>
          {ROWS.map(({ used, limit }) => {
            const u = budgets.used[used];
            const l = budgets.limits[limit] ?? null;
            const share = l ? u / l : 0;
            const tone = share >= 1 ? "red" : share >= 0.8 ? "ochre" : "sage";
            return (
              <div key={used} data-tone={l ? tone : undefined}>
                <dt>{sentenceCase(budgetWord(used))}</dt>
                <dd>
                  {amount(used, u)}
                  <span className={styles.soft}>
                    {l === null ? " · no limit" : ` / ${amount(used, l)}`}
                  </span>
                </dd>
                {l !== null && l > 0 && (
                  <span className={styles.budgetBar}>
                    <Meter
                      fill={share}
                      tone={tone}
                      zones={[{ from: 0.8, to: 1, tone: "ochre" }]}
                      label={`${amount(used, u)} of ${amount(used, l)} ${budgetWord(used)}`}
                    />
                  </span>
                )}
              </div>
            );
          })}
        </dl>
      </Panel>
    </section>
  );
}

/** Who let an action run, in a few words. */
function allowedBy(execution: Execution): string | null {
  const auth = execution.authorization;
  if (!auth) return null;
  if (auth.kind === "policy") return "A policy rule";
  return auth.channel && auth.channel !== "web"
    ? `You, in ${auth.channel.replace("chat:", "")}`
    : "You";
}

/** Every action the operation proposed, its state and who allowed it. */
export function ActionsPanel({
  executions,
  hostName,
  onOpen,
}: {
  executions: Execution[];
  hostName: (id: string) => string;
  onOpen: (step: string) => void;
}) {
  return (
    <section aria-labelledby="actions-title">
      <SectionHeading id="actions-title" note={executions.length || undefined}>
        Actions
      </SectionHeading>
      <Panel className={styles.sidePanel}>
        {executions.length === 0 ? (
          <EmptyState>No actions proposed. Reading evidence needs no approval.</EmptyState>
        ) : (
          <ul className={styles.actions}>
            {executions.map((e) => {
              const look = executionLook(e.state);
              return (
                <li key={e.step}>
                  {/* Like the Work rows: a stitched state tile, what and where, and the whole
                      row opens the step. */}
                  <RowButton
                    className={styles.actionRow}
                    onClick={() => onOpen(e.step)}
                    aria-label={`${sentenceCase(contractName(e.contract).replaceAll("_", " "))}${
                      e.target ? ` ${e.target}` : ""
                    }: ${look.label}. Open the step`}
                  >
                    <StitchedTile tone={look.tone} label={look.label}>
                      <Icon name={look.icon} size={16} />
                    </StitchedTile>
                    <span className={styles.actionBody}>
                      <span className={styles.actionName}>
                        {sentenceCase(contractName(e.contract).replaceAll("_", " "))}
                        {e.target && <span className={styles.actionTarget}>{e.target}</span>}
                      </span>
                      <span className={styles.actionMeta}>
                        <HostName>{hostName(e.host_id)}</HostName>
                        <StatusText tone={look.tone} icon={look.icon}>
                          {look.label}
                        </StatusText>
                      </span>
                      {allowedBy(e) && (
                        <small className={styles.soft}>Allowed by: {allowedBy(e)}</small>
                      )}
                    </span>
                    <Icon name="chevron" size={14} className={styles.actionChevron} />
                  </RowButton>
                </li>
              );
            })}
          </ul>
        )}
      </Panel>
    </section>
  );
}
