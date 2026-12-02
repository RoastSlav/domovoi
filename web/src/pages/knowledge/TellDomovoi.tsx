/**
 * Telling Domovoi something, in a dialog: a fact, a link or a named thing, with room to write.
 * Each opening starts a fresh form; what was saved is said on the page once the dialog closes.
 */
import { useState } from "react";
import type { Schemas } from "../../api/client";
import { Modal } from "../../ui/Modal";
import { StateForm } from "./StateForm";

/** The dialog. `hostId` preselects a host; `onSaved` gets what was saved, in words. */
export function TellDomovoi({
  open,
  hosts,
  entities,
  hostId,
  onClose,
  onSaved,
}: {
  open: boolean;
  hosts: Schemas["HostDto"][];
  entities: Schemas["EntityDto"][];
  hostId?: string;
  onClose: () => void;
  onSaved: (said: string | null) => void;
}) {
  const [round, setRound] = useState(0);
  const [wasOpen, setWasOpen] = useState(open);
  if (open !== wasOpen) {
    setWasOpen(open);
    if (open) setRound(round + 1);
  }
  return (
    <Modal
      open={open}
      onClose={onClose}
      title="Tell Domovoi something"
      note="What you say here is your word: investigations and the Operator rely on it."
    >
      <StateForm
        key={round}
        hosts={hosts}
        entities={entities}
        hostId={hostId}
        onDone={onClose}
        onSaved={onSaved}
      />
    </Modal>
  );
}
