/**
 * Whether Domovoi acts on its own right now, above every policy tab so it is never hidden:
 * running or paused (who, when, why), and each rule whose breaker tripped. Pausing takes a
 * reason and no password, so stopping is never slower than starting; resuming and resetting a
 * breaker widen what may happen unattended, so they ask for the password.
 */
import { useId, useState } from "react";
import { Hanging } from "../../ui/Hanging";
import { Button, Panel, Tag } from "../../ui/kit";
import { PopOnChange } from "../../ui/PopOnChange";
import { LoadError } from "../../ui/states";
import { Result } from "../incidents/Result";
import { relative, Time } from "../incidents/Time";
import { PasswordConfirm } from "./PasswordConfirm";
import { useAutonomy, usePolicyCommands } from "./queries";
import { actorWords } from "./words";
import styles from "./Policy.module.css";

/** The strip. `alone` names the published rules that may act alone. */
export function AutonomyStrip({ alone }: { alone: string[] }) {
  const autonomy = useAutonomy();
  const { pause, resume, reset } = usePolicyCommands();
  const last = [pause, resume, reset].find((m) => !m.isIdle);

  if (autonomy.isError)
    return <LoadError error={autonomy.error} onRetry={() => void autonomy.refetch()} />;
  if (autonomy.isPending)
    return (
      <Panel className={styles.strip} aria-busy="true">
        <div className={styles.stripLine} />
      </Panel>
    );

  const state = autonomy.data;
  if (state === null) {
    return (
      <Panel className={styles.strip} role="status">
        <div className={styles.stripLine}>
          <Tag tone="soft" icon="approval">
            Asks you for everything
          </Tag>
          <span className={styles.soft}>
            This hub runs no unattended work, so every action waits for your approval.
          </span>
        </div>
      </Panel>
    );
  }

  const held = new Set(state.suspended_rules.map((s) => s.rule));
  const allowCount = alone.filter((id) => !held.has(id)).length;
  const trouble = state.paused || held.size > 0;
  return (
    <Panel level={trouble ? 2 : 1} className={styles.strip} aria-label="Acting on its own">
      <div
        className={styles.stripLine}
        data-tone={state.paused ? "red" : allowCount > 0 ? "sage" : undefined}
      >
        <PopOnChange value={state.paused ? "paused" : allowCount > 0 ? "running" : "asking"}>
          {state.paused ? (
            <Tag tone="red" icon="pause">
              Paused
            </Tag>
          ) : allowCount > 0 ? (
            <Tag tone="sage" icon="play">
              Acting on its own
            </Tag>
          ) : (
            <Tag tone="soft" icon="approval">
              Asks you for everything
            </Tag>
          )}
        </PopOnChange>
        <span className={styles.stripText}>
          {state.paused ? (
            <>
              Nothing runs unattended. Paused
              {state.paused_by && ` by ${actorWords(state.paused_by)}`}
              {state.paused_at && <> {relative(state.paused_at)}</>}
              {state.reason && <>: “{state.reason}”</>}
            </>
          ) : allowCount > 0 ? (
            `Within your rules: ${allowCount} ${allowCount === 1 ? "rule lets" : "rules let"} Domovoi act without asking.`
          ) : (
            "No published rule lets Domovoi act without asking yet."
          )}
        </span>
        <span className={styles.stripAction}>
          {state.paused ? (
            <PasswordConfirm
              label="Resume…"
              icon="play"
              question="Let Domovoi act on its own again?"
              why="Rules that allow unattended work start running again, within their limits."
              confirm="Resume"
              onConfirm={(password) => resume.mutate(password)}
            />
          ) : (
            <PauseButton onPause={(reason) => pause.mutate(reason)} />
          )}
        </span>
      </div>
      {state.suspended_rules.map((s) => (
        <div key={s.rule} className={styles.stripLine} data-tone="red">
          <Tag tone="red" icon="alert">
            On hold
          </Tag>
          <span className={styles.stripText}>
            <span className={styles.mono}>{s.rule}</span> failed {s.failures}{" "}
            {s.failures === 1 ? "time" : "times"} since <Time at={s.since} exact />, so it stopped
            acting alone; matching actions ask you until you reset it.
          </span>
          <span className={styles.stripAction}>
            <PasswordConfirm
              label="Reset…"
              icon="refresh"
              question={`Let ${s.rule} act on its own again?`}
              why="The failures so far stop counting. Check why it failed first."
              confirm="Reset"
              onConfirm={(password) => reset.mutate({ rule: s.rule, password })}
            />
          </span>
        </div>
      ))}
      {last && (
        <Result
          of={last}
          success={
            last === pause ? "Paused." : last === resume ? "Acting on its own again." : "Reset."
          }
        />
      )}
    </Panel>
  );
}

/** Pause: a reason, then the pause. No password, on purpose. */
function PauseButton({ onPause }: { onPause: (reason: string) => void }) {
  const id = useId();
  const [reason, setReason] = useState("");
  const words = reason.trim();
  return (
    <Hanging label="Pause…" icon="pause" cardLabel="Pause unattended work">
      {(close) => (
        <form
          className={styles.hangForm}
          onSubmit={(event) => {
            event.preventDefault();
            onPause(words);
            setReason("");
            close();
          }}
        >
          <p className={styles.hangTitle}>Stop everything unattended?</p>
          <p className={styles.soft}>
            Nothing runs on its own until you resume; actions you approve still run.
          </p>
          <div className={styles.field}>
            <label htmlFor={`${id}-reason`}>Why</label>
            <input
              id={`${id}-reason`}
              value={reason}
              maxLength={280}
              placeholder="Working on the NAS tonight"
              onChange={(e) => setReason(e.target.value)}
            />
          </div>
          <div className={styles.hangActions}>
            <Button variant="link" onClick={close}>
              Not now
            </Button>
            <Button
              type="submit"
              variant="primary"
              icon="pause"
              disabledReason={words ? undefined : "Say why, in a few words."}
            >
              Pause
            </Button>
          </div>
        </form>
      )}
    </Hanging>
  );
}
