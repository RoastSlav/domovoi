/**
 * Tries a connection with the section's values as edited, saved or not: posts a test message,
 * pings the heartbeat or asks the model. For a model it can also list the provider's models, and
 * a click on one fills the Model field. A test of a changed local CLI runs a program, so it asks
 * for the password first.
 */
import { Button, StatusText } from "../../ui/kit";
import { describeError } from "../../ui/states";
import { PasswordConfirm } from "../policy/PasswordConfirm";
import { useSettingsState } from "./context";
import { patchOf, type Drafts } from "./model";
import { useConnectionTest, useModelList } from "./queries";
import styles from "./Settings.module.css";

/** The test row of one section. */
export function ConnectionTest({
  kind,
  slot,
  prefix,
  label,
}: {
  kind: "discord" | "heartbeat" | "llm";
  slot?: "primary" | "secondary";
  prefix: string;
  label: string;
}) {
  const state = useSettingsState();
  const test = useConnectionTest(kind);
  const models = useModelList();
  const mine: Drafts = Object.fromEntries(
    Object.entries(state.drafts).filter(([p]) => p === prefix || p.startsWith(`${prefix}.`)),
  );
  const changes = patchOf(mine);
  const runsProgram = Object.keys(mine).some((p) => /^llm\.[^.]+\.cli(\.|$)/.test(p));
  const run = (password?: string) => test.mutate({ changes, slot, password });
  const list = (password?: string) => models.mutate({ changes, slot: slot ?? "primary", password });
  const configured =
    kind === "llm"
      ? Boolean(
          mine[`${prefix}.kind`] ??
          (slot === "secondary" ? state.summary.llm_secondary : state.summary.llm_primary),
        )
      : true;
  const why = configured ? undefined : "Choose a provider first.";

  return (
    <div className={styles.testRow}>
      <div className={styles.testActions}>
        {runsProgram ? (
          <PasswordConfirm
            label={label}
            icon="send"
            question="Run the changed program?"
            why="The test runs the CLI you entered on the hub."
            confirm="Run the test"
            disabledReason={why}
            onConfirm={run}
          />
        ) : (
          <Button
            icon="send"
            onClick={() => run()}
            disabledReason={test.isPending ? "Testing…" : why}
          >
            {test.isPending ? "Testing…" : label}
          </Button>
        )}
        {kind === "llm" && !runsProgram && (
          <Button
            variant="link"
            onClick={() => list()}
            disabledReason={models.isPending ? "Asking for the list…" : why}
          >
            Show its models
          </Button>
        )}
        <span role="status" className={styles.testResult}>
          {test.isError && (
            <span key="err" className={styles.shake}>
              <StatusText tone="red" icon="alert">
                {describeError(test.error)}
              </StatusText>
            </span>
          )}
          {test.data && (
            <span
              key={`${test.data.ok}:${test.submittedAt}`}
              className={test.data.ok ? styles.riseIn : styles.shake}
            >
              <StatusText tone={test.data.ok ? "sage" : "red"} icon={test.data.ok ? "ok" : "alert"}>
                {test.data.message} · {test.data.latency_ms} ms
              </StatusText>
            </span>
          )}
        </span>
      </div>
      {models.isError && <p className={styles.problem}>{describeError(models.error)}</p>}
      {models.data && (
        <div className={styles.modelList} aria-label="Models this provider offers">
          {models.data.models.length === 0 && <span className={styles.soft}>It offers none.</span>}
          {models.data.models.slice(0, 40).map((m) => (
            <Button
              key={m}
              size="small"
              variant="plain"
              onClick={() => state.set(`${prefix}.model`, m)}
            >
              {m}
            </Button>
          ))}
        </div>
      )}
    </div>
  );
}
