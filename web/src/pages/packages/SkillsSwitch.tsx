/**
 * Switching a package's skills on or off on one host. Installing never switches them on: this is
 * the separate decision that lets signed third-party code run, so it asks for the package name and
 * the password every time, and the agent checks the signer and the installed files again.
 */
import { useState, type FormEvent } from "react";
import type { Schemas } from "../../api/client";
import { Hanging } from "../../ui/Hanging";
import { Button } from "../../ui/kit";
import { Result } from "../incidents/Result";
import { ConfirmFields, EMPTY, confirmMissing, type Entered } from "./ConfirmFields";
import { usePackageCommands } from "./queries";
import styles from "./Packages.module.css";

type Copy = Schemas["HostPackageDto"];

/** Why the switch cannot be used now, or nothing. */
function blockedBy(copy: Copy, packagesOn: boolean, connected: boolean): string | undefined {
  if (!packagesOn) return "Packages are switched off on this hub (Settings).";
  if (copy.skills.length === 0) return "This package has no skills.";
  if (copy.status === "disabled_untrusted_key") return "The host no longer trusts its signer.";
  if (copy.status === "missing_files") return "Its files are missing on the host; reinstall it.";
  if (!connected) return "The host is offline.";
  return undefined;
}

/** The switch button with its confirm hanging from it. */
export function SkillsSwitch({
  host,
  copy,
  packagesOn,
  connected,
  align,
}: {
  host: string;
  copy: Copy;
  packagesOn: boolean;
  connected: boolean;
  align?: "left" | "right";
}) {
  const { setSkills } = usePackageCommands();
  const [entered, setEntered] = useState<Entered>(EMPTY);
  const on = Boolean(copy.skills_enabled);
  const missing = confirmMissing(copy.name, entered);

  const submit = (event: FormEvent, close: () => void) => {
    event.preventDefault();
    if (missing) return;
    setSkills.mutate(
      {
        host,
        name: copy.name,
        body: {
          version: copy.version,
          enabled: !on,
          confirm_text: entered.typed,
          password: entered.password,
        },
      },
      {
        onSuccess: () => {
          setEntered(EMPTY);
          close();
        },
      },
    );
  };

  return (
    <Hanging
      label={on ? "Switch skills off…" : "Switch skills on…"}
      icon={on ? "pause" : "play"}
      align={align}
      cardLabel={on ? "Switch the package's skills off" : "Switch the package's skills on"}
      disabledReason={blockedBy(copy, packagesOn, connected)}
    >
      {(close) => (
        <form className={styles.hangForm} onSubmit={(e) => submit(e, close)}>
          <p className={styles.hangTitle}>
            {on ? "Stop" : "Let"} {copy.name}'s {copy.skills.length === 1 ? "skill" : "skills"}{" "}
            {on ? "running" : "run"} on {host}?
          </p>
          <p className={styles.soft}>
            {on
              ? "They stay installed; nothing can ask for them until they are switched on again."
              : "Each run still needs its own approval. The agent checks the signer and the files first."}
          </p>
          <code className={styles.skillNames}>{copy.skills.join(", ")}</code>
          <ConfirmFields
            name={copy.name}
            entered={entered}
            onChange={setEntered}
            why="Asked every time a package's skills are switched."
          />
          <div className={styles.hangActions}>
            <Button variant="link" onClick={close}>
              Back
            </Button>
            <Button
              type="submit"
              variant="primary"
              icon={on ? "pause" : "play"}
              disabledReason={setSkills.isPending ? "Asking the host…" : missing}
            >
              {on ? "Switch off" : "Switch on"}
            </Button>
          </div>
          <Result of={setSkills} success="Done." />
        </form>
      )}
    </Hanging>
  );
}
