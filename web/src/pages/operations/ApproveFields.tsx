/** The confirmation fields an approval needs: typed text, the password, an acknowledgement. */
import { Checkbox } from "../../ui/fields";
import type { Entered, Gate } from "./approvalGate";
import styles from "./OperationPage.module.css";

/** Nothing for a plain approval; otherwise the fields the gate asks for. */
export function ApproveFields({
  gate,
  entered,
  onChange,
}: {
  gate: Gate;
  entered: Entered;
  onChange: (next: Entered) => void;
}) {
  if (gate.kind === "plain") return null;
  const set = (patch: Partial<Entered>) => onChange({ ...entered, ...patch });
  const what =
    gate.kind === "block"
      ? "the source"
      : gate.kind === "restart"
        ? "the name"
        : "the skill's name";

  return (
    <div className={styles.confirmFields}>
      {gate.kind === "block" && gate.unverified && (
        <div className={styles.unverified} role="note">
          <p>
            <b>Coverage cannot be verified</b> ({gate.unverified.reason.replaceAll("_", " ")}).
            These paths are NOT protected while the block holds:
          </p>
          <ul>
            {gate.unverified.paths.length === 0 ? (
              <li>The helper did not report which paths stay reachable.</li>
            ) : (
              gate.unverified.paths.map((p) => <li key={p}>{p}</li>)
            )}
          </ul>
          <Checkbox
            checked={entered.acknowledged}
            onChange={(acknowledged) => set({ acknowledged })}
          >
            I read this and approve the block anyway
          </Checkbox>
        </div>
      )}
      <label className={styles.field}>
        <span>
          Type {what} to confirm: <code className={styles.expect}>{gate.expect}</code>
        </span>
        <input
          value={entered.typed}
          autoComplete="off"
          spellCheck={false}
          onChange={(e) => set({ typed: e.target.value })}
        />
      </label>
      {(gate.kind === "restart" || gate.kind === "block") && (
        <label className={styles.field}>
          <span>Your password</span>
          <input
            type="password"
            autoComplete="current-password"
            value={entered.password}
            onChange={(e) => set({ password: e.target.value })}
          />
          <small>
            {gate.kind === "restart"
              ? "A restart is approved with your password, every time."
              : "A firewall block is approved with your password, every time."}
          </small>
        </label>
      )}
    </div>
  );
}
