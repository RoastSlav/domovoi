/** Choose how long to mute an incident: 1 hour, 4 hours, until 08:00 tomorrow, or a set time. */
import { useId, useState, type FormEvent } from "react";
import { Button } from "../../ui/kit";
import { MUTE_MAX_MINUTES, minutesUntilMorning } from "./rules";
import styles from "./Actions.module.css";

const CHOICES = [
  { id: "1h", label: "1 hour" },
  { id: "4h", label: "4 hours" },
  { id: "morning", label: "Until tomorrow 08:00" },
  { id: "custom", label: "Until a time I choose" },
] as const;

type ChoiceId = (typeof CHOICES)[number]["id"];

function minutesFor(choice: ChoiceId, custom: string): number | string {
  switch (choice) {
    case "1h":
      return 60;
    case "4h":
      return 240;
    case "morning":
      return minutesUntilMorning();
    case "custom": {
      if (!custom) {
        return "Choose the time the mute ends.";
      }
      const minutes = Math.ceil((new Date(custom).getTime() - Date.now()) / 60_000);
      if (!(minutes >= 1)) {
        return "Choose a time in the future.";
      }
      if (minutes > MUTE_MAX_MINUTES) {
        return "A mute can last at most 7 days.";
      }
      return minutes;
    }
  }
}

/** The mute choices and the confirm button; `onMute` gets the length in minutes. */
export function MuteForm({
  pending,
  onMute,
  onCancel,
}: {
  pending: boolean;
  onMute: (minutes: number) => void;
  onCancel: () => void;
}) {
  const id = useId();
  const [choice, setChoice] = useState<ChoiceId>("1h");
  const [custom, setCustom] = useState("");
  const minutes = minutesFor(choice, custom);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (typeof minutes === "number") {
      onMute(minutes);
    }
  };

  return (
    <form className={styles.form} onSubmit={submit} aria-label="Mute this incident">
      <fieldset className={styles.choices}>
        <legend>Mute for</legend>
        {CHOICES.map((c) => (
          <label key={c.id} className={styles.choice}>
            <input
              type="radio"
              name={`${id}-mute`}
              checked={choice === c.id}
              onChange={() => setChoice(c.id)}
            />
            {c.label}
          </label>
        ))}
      </fieldset>
      {choice === "custom" && (
        <label className={styles.field}>
          <span>Mute ends at</span>
          <input type="datetime-local" value={custom} onChange={(e) => setCustom(e.target.value)} />
        </label>
      )}
      <p className={styles.hint}>
        A muted incident still records every firing and keeps its severity. It opens again by itself
        when the mute ends.
      </p>
      <div className={styles.formActions}>
        <Button
          type="submit"
          variant="primary"
          icon="clock"
          disabledReason={pending ? "Muting…" : typeof minutes === "string" ? minutes : undefined}
        >
          Mute
        </Button>
        <Button variant="link" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
