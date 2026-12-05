/** Acknowledge, mute, unmute and dismiss, each legal only in the states the hub allows. */
import { useState } from "react";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Button } from "../../ui/kit";
import { DismissForm } from "./DismissForm";
import { MuteForm } from "./MuteForm";
import { suggestedReason } from "./answerReason";
import { useIncident, useIncidentCommands } from "./queries";
import { Result } from "./Result";
import { ackBlocked, dismissBlocked, muteBlocked } from "./rules";
import styles from "./Actions.module.css";

type Open = "mute" | "dismiss" | null;

/** The command row of the incident header and the form of whichever command is open. */
export function IncidentActions({ incident }: { incident: Schemas["IncidentSummary"] }) {
  const commands = useIncidentCommands(incident.id);
  // Whatever the owner already said to the investigation's question starts the reason.
  const reason = suggestedReason(useIncident(incident.id).data?.operations ?? []);
  const [open, setOpen] = useState<Open>(null);
  // The form last opened stays rendered while the collapse closes, so Cancel animates too.
  const [shown, setShown] = useState<Exclude<Open, null>>("mute");
  if (open && open !== shown) {
    setShown(open);
  }
  const { ack, mute, unmute, dismiss } = commands;
  const muted = incident.status === "muted";
  const reset = () => [ack, mute, unmute, dismiss].forEach((m) => m.reset());
  const toggle = (which: Exclude<Open, null>) => {
    reset();
    setOpen(open === which ? null : which);
  };

  return (
    <div className={styles.actions}>
      <div className={styles.row}>
        <Button
          icon="personCheck"
          onClick={() => {
            reset();
            setOpen(null);
            ack.mutate();
          }}
          disabledReason={ack.isPending ? "Acknowledging…" : ackBlocked(incident)}
        >
          Acknowledge
        </Button>
        {muted ? (
          <Button
            icon="clock"
            onClick={() => {
              reset();
              setOpen(null);
              unmute.mutate();
            }}
            disabledReason={unmute.isPending ? "Unmuting…" : undefined}
          >
            Unmute
          </Button>
        ) : (
          <Button
            icon="clock"
            aria-expanded={open === "mute"}
            onClick={() => toggle("mute")}
            disabledReason={muteBlocked(incident)}
          >
            Mute…
          </Button>
        )}
        <Button
          icon="ok"
          aria-expanded={open === "dismiss"}
          onClick={() => toggle("dismiss")}
          disabledReason={dismissBlocked(incident)}
        >
          Dismiss as expected…
        </Button>
      </div>

      <Collapse open={open !== null && !(open === "mute" && muted)}>
        {shown === "mute" ? (
          <MuteForm
            pending={mute.isPending}
            onCancel={() => setOpen(null)}
            onMute={(minutes) => mute.mutate(minutes, { onSuccess: () => setOpen(null) })}
          />
        ) : (
          <DismissForm
            check={incident.check}
            target={incident.target}
            pending={dismiss.isPending}
            initialReason={reason}
            onCancel={() => setOpen(null)}
            onDismiss={(body) => dismiss.mutate(body, { onSuccess: () => setOpen(null) })}
          />
        )}
      </Collapse>

      <div aria-live="polite">
        <Result of={ack} success="Acknowledged. It stays open until it stops firing." />
        <Result of={mute} success="Muted. It opens again by itself when the mute ends." />
        <Result of={unmute} success="Unmuted. It is open again." />
        <Result of={dismiss} success="Dismissed as expected. The incident is closed." />
      </div>
    </div>
  );
}
