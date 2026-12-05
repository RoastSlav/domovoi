/**
 * Tries a connection with the section's values as edited, saved or not: posts a test message,
 * pings the heartbeat or asks the model. For a model it can also fold open the provider's models,
 * where Use fills the Model field. A test of a changed local CLI runs a program, so it asks
 * for the password first, and so does a changed Discord webhook address. Once a model's saved settings change and the hub has restarted with
 * them, the model is asked once by itself, which shows at once whether it works.
 */
import { useEffect, useRef, useState } from "react";
import { Collapse } from "../../ui/Collapse";
import { Button, StatusText } from "../../ui/kit";
import { describeError } from "../../ui/states";
import { PasswordConfirm } from "../policy/PasswordConfirm";
import { useSettingsState } from "./context";
import { patchOf, valueAt, type Drafts } from "./model";
import { ModelList } from "./ModelList";
import { useConnectionTest, useModelList } from "./queries";
import styles from "./Settings.module.css";

/** The test row of one section. */
export function ConnectionTest({
  kind,
  slot,
  prefix,
  label,
}: {
  kind: "discord" | "discord-webhook" | "telegram" | "heartbeat" | "llm";
  slot?: "primary" | "secondary";
  prefix: string;
  label: string;
}) {
  const state = useSettingsState();
  const test = useConnectionTest(kind);
  const models = useModelList();
  const [listOpen, setListOpen] = useState(false);
  // The last answer stays on screen while a new one is asked for, so reopening never flashes.
  const [offered, setOffered] = useState<readonly string[] | null>(null);
  const mine: Drafts = Object.fromEntries(
    Object.entries(state.drafts).filter(([p]) => p === prefix || p.startsWith(`${prefix}.`)),
  );
  const changes = patchOf(mine);
  const runsProgram = Object.keys(mine).some((p) => /^llm\.[^.]+\.cli(\.|$)/.test(p));
  // A changed webhook address is a secret the hub will post to, so testing it asks for the password.
  const needsPassword = runsProgram || (kind === "discord-webhook" && Object.keys(mine).length > 0);
  const run = (password?: string) => test.mutate({ changes, slot, password });
  const list = () =>
    models.mutate(
      { changes, slot: slot ?? "primary" },
      { onSuccess: (answer) => setOffered(answer.models) },
    );
  const toggleList = () => {
    if (!listOpen) list();
    setListOpen(!listOpen);
  };
  const configured =
    kind === "llm"
      ? Boolean(
          mine[`${prefix}.kind`] ??
          (slot === "secondary" ? state.summary.llm_secondary : state.summary.llm_primary),
        )
      : true;
  const why = configured ? undefined : "Choose a provider first.";

  // The saved model settings as the hub runs them; a change asks the model once by itself.
  const last = state.editable.last_apply;
  const running =
    !last || (last.state === "applied" && (last.revision ?? 0) >= state.editable.revision);
  const savedKey = JSON.stringify(valueAt(state.editable.values, prefix) ?? null);
  const askedFor = useRef(savedKey);
  const unsaved = Object.keys(mine).length > 0;
  const { mutate } = test;
  useEffect(() => {
    if (kind !== "llm" || !configured || !running || unsaved || savedKey === askedFor.current)
      return;
    askedFor.current = savedKey;
    mutate({ changes: {}, slot });
  }, [kind, configured, running, unsaved, savedKey, mutate, slot]);

  return (
    <div className={styles.testRow}>
      <div className={styles.testActions}>
        {needsPassword ? (
          <PasswordConfirm
            label={label}
            icon="send"
            question={
              runsProgram ? "Run the changed program?" : "Send a test with the unsaved address?"
            }
            why={
              runsProgram
                ? "The test runs the CLI you entered on the hub."
                : "The test posts to the address you entered, from the hub."
            }
            confirm={runsProgram ? "Run the test" : "Send the test"}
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
        {kind === "llm" && !needsPassword && (
          <Button
            icon={listOpen ? "chevronDown" : "chevron"}
            aria-expanded={listOpen}
            onClick={toggleList}
            disabledReason={why}
          >
            {listOpen ? "Hide its models" : "Show its models"}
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
      <Collapse open={listOpen && !needsPassword}>
        <div className={styles.modelsSlot}>
          {models.isPending && offered === null && (
            <p className={styles.modelsHead}>Asking the provider for its list…</p>
          )}
          {models.isError && <p className={styles.problem}>{describeError(models.error)}</p>}
          {offered !== null && !models.isError && (
            <ModelList path={`${prefix}.model`} models={offered} />
          )}
        </div>
      </Collapse>
    </div>
  );
}
