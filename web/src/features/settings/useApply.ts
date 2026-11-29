// feedback-ok: the caller catches the thrown error and shows it next to the Save button
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { waitForHealthy } from "../../api/health";
import { useSaveSettings, type SaveRequest } from "../../api/hooks/settings";
import { keys } from "../../api/queryClient";
import type { Settings } from "../../api/types";

/** Where a save is: idle, waiting for the restart, back online, saved for later, or slow. */
export type ApplyPhase = "idle" | "applying" | "applied" | "failed" | "saved" | "slow";

/**
 * Saves settings and, when the hub restarts to apply them, waits until it answers again.
 * "Back online" is only said once the session query succeeds again, because that is the
 * first request that needs the whole hub. It then refetches what a restart changes:
 * settings, hosts, the release check and the navigation counts.
 */
export function useApplySettings() {
  const save = useSaveSettings();
  const client = useQueryClient();
  const [phase, setPhase] = useState<ApplyPhase>("idle");
  const [note, setNote] = useState<string | undefined>();
  const [failure, setFailure] = useState<string | undefined>();

  const run = async (request: SaveRequest) => {
    setPhase("idle");
    setNote(undefined);
    setFailure(undefined);
    const saved = await save.mutateAsync(request);
    setNote(saved.note ?? undefined);
    if (saved.restarting) {
      setPhase("applying");
      const healthy = await waitForHealthy();
      let back = healthy;
      try {
        // Only a session query that is on screen is refetched; the settings page watches it.
        await client.refetchQueries({ queryKey: keys.session }, { throwOnError: true });
      } catch {
        back = false;
      }
      // A restart changes what the hub is and who is connected to it, nothing else.
      await Promise.all(
        [keys.settings, keys.hosts, keys.update, keys.overview].map((queryKey) =>
          client.invalidateQueries({ queryKey }),
        ),
      );
      // The restart can still roll the change back; the reply cannot say, the settings can.
      const last = client.getQueryData<Settings>(keys.settings)?.editable?.last_apply as
        | { ok?: boolean; message?: string }
        | null
        | undefined;
      if (back && last?.ok === false) {
        setFailure(last.message);
        setPhase("failed");
      } else {
        setPhase(back ? "applied" : "slow");
      }
    } else {
      await client.invalidateQueries({ queryKey: keys.settings });
      setPhase("saved");
    }
    return saved;
  };

  return {
    run,
    phase,
    /** What the hub said about the restart beyond "saved", when it said something. */
    note,
    /** Why the hub rolled the change back, when the restart could not apply it. */
    failure,
    pending: save.isPending || phase === "applying",
    /** Forgets the outcome, once the person has read it. */
    dismiss: () => setPhase("idle"),
  };
}

/** What to tell people about `phase`. */
export function phaseText(phase: ApplyPhase): string | undefined {
  switch (phase) {
    case "applying":
      return "Saved. Restarting to apply it.";
    case "applied":
      return "Back online. The new settings are in use.";
    case "failed":
      return "Back online, but the new settings could not be applied. The previous ones are back.";
    case "saved":
      return "Saved. The new settings apply when the hub next starts.";
    case "slow":
      return "Saved, but the hub has not come back yet. Reload this page in a minute.";
    default:
      return undefined;
  }
}
