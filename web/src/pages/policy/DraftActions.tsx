/**
 * The draft's destructive actions, each a confirm hanging from its button: discarding the whole
 * draft, and removing one rule (with the password when the rule is a locked prohibition).
 */
import { Hanging } from "../../ui/Hanging";
import { Button } from "../../ui/kit";
import { Result } from "../incidents/Result";
import { PasswordConfirm } from "./PasswordConfirm";
import { usePolicyCommands, type Rule } from "./queries";
import styles from "./Policy.module.css";

/** Discard draft…: the draft goes; the active version is untouched. */
export function DiscardDraft({ revision }: { revision: number }) {
  const { discard } = usePolicyCommands();
  return (
    <>
      <Hanging label="Discard draft…" icon="trash" danger cardLabel="Confirm: discard the draft">
        {(close) => (
          <>
            <p className={styles.hangTitle}>Discard this draft?</p>
            <p className={styles.soft}>
              Every change in it goes. What the hub does now stays as it is.
            </p>
            <div className={styles.hangActions}>
              <Button variant="link" onClick={close}>
                Keep it
              </Button>
              <Button
                variant="danger"
                onClick={() => {
                  discard.mutate(revision);
                  close();
                }}
              >
                Discard draft
              </Button>
            </div>
          </>
        )}
      </Hanging>
      {discard.isError && <Result of={discard} success="" />}
    </>
  );
}

/** Remove on one rule of the draft: at once, or after the password for a locked prohibition. */
export function RemoveRule({
  rule,
  onRemove,
}: {
  rule: Rule;
  onRemove: (rule: Rule, password?: string) => void;
}) {
  if (rule.locked) {
    return (
      <PasswordConfirm
        small
        danger
        label="Remove…"
        icon="trash"
        question={`Remove the locked prohibition ${rule.id}?`}
        why="Once published, what it forbade is decided by the other rules again."
        confirm="Remove prohibition"
        onConfirm={(password) => onRemove(rule, password)}
      />
    );
  }
  // Removing an ordinary rule is undone with Put back, so it needs no confirm.
  return (
    <Button size="small" icon="trash" onClick={() => onRemove(rule)}>
      Remove
    </Button>
  );
}
