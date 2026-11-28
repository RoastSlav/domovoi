import { useState } from "react";
import { useDecideFinding, type FirstScanDecision } from "../../api/hooks/firstScan";
import type { IncidentSummary } from "../../api/types";
import {
  Button,
  Dialog,
  ErrorDetail,
  Field,
  InlineMessage,
  Select,
  Stack,
  Textarea,
  useActionFeedback,
} from "../../components";
import { isGuardedCheck } from "../../design/guardedChecks";
import { useStepUp } from "../knowledge/useStepUp";

/** The longest note the hub takes, in characters. */
const MAX_NOTE_CHARS = 500;

/** How long the known condition lasts, in minutes; `null` means until somebody removes it. */
const LASTS: { label: string; minutes: number | null }[] = [
  { label: "Until I remove it", minutes: null },
  { label: "1 day", minutes: 1440 },
  { label: "1 week", minutes: 10080 },
  { label: "30 days", minutes: 43200 },
];

/**
 * Says that a finding of the first scan is expected: a note, and how long the known condition
 * lasts. It is audited with the person who decided. A security check needs the password.
 */
export function ExpectedFindingDialog({
  host,
  incident,
  onClose,
}: {
  host: string;
  incident: IncidentSummary;
  onClose: () => void;
}) {
  const [note, setNote] = useState("");
  const [lasts, setLasts] = useState(0);
  const decide = useActionFeedback(useDecideFinding(host), {
    success: "Marked as expected: it is now a known condition",
    error: "mark the finding as expected",
    errorDisplay: "inline",
  });
  const stepUp = useStepUp<FirstScanDecision>({
    confirmLabel: "Mark as expected",
    reason: () =>
      "A known condition for a security check keeps its findings quiet. Enter your password to create it.",
    run: (body, password, callbacks) =>
      decide.mutate(
        { id: incident.id, body: password === undefined ? body : { ...body, password } },
        {
          ...callbacks,
          onSuccess: (data) => {
            callbacks.onSuccess?.(data);
            onClose();
          },
        },
      ),
    busy: decide.isPending,
    error: decide.error,
    reset: decide.reset,
  });
  if (stepUp.dialog) {
    return stepUp.dialog;
  }
  const minutes = LASTS[lasts]?.minutes ?? null;
  return (
    <Dialog
      title="Mark as expected"
      onClose={onClose}
      actions={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button
            variant="primary"
            loading={decide.isPending}
            disabledReason={note.trim() === "" ? "Say why it is expected first." : undefined}
            onClick={() =>
              stepUp.start(
                {
                  decision: "expected",
                  note: note.trim(),
                  expires_in_minutes: minutes,
                },
                isGuardedCheck(incident.check),
              )
            }
          >
            Mark as expected
          </Button>
        </>
      }
    >
      <Stack gap={3}>
        <p>{incident.title}</p>
        <Field
          label="Why is this expected?"
          required
          hint="For example: this service is not used on this machine."
        >
          <Textarea
            value={note}
            maxLength={MAX_NOTE_CHARS}
            onChange={(event) => setNote(event.target.value)}
          />
        </Field>
        <Field
          label="It stays expected for"
          hint="The incident closes and a known condition is made. If the check keeps failing it reopens quietly, without an alert."
        >
          <Select value={lasts} onChange={(event) => setLasts(Number(event.target.value))}>
            {LASTS.map((option, index) => (
              <option key={option.label} value={index}>
                {option.label}
              </option>
            ))}
          </Select>
        </Field>
        {stepUp.inline && (
          <InlineMessage tone="danger" title={stepUp.inline.title}>
            <ErrorDetail error={stepUp.inline} />
          </InlineMessage>
        )}
      </Stack>
    </Dialog>
  );
}
