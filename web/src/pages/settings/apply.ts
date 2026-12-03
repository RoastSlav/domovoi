/**
 * Saving one group's changes and following the hub through its restart. A save that restarts
 * the hub is not done when the hub answers: the page polls the settings until `last_apply`
 * names the saved revision as applied, or says it was rolled back (and why). Requests fail
 * while the hub restarts; that is the restart, not an error.
 */
import { useEffect, useState } from "react";
import { ApiError } from "../../api/client";
import { patchOf, type Drafts } from "./model";
import {
  isRolledBack,
  isStale,
  useSaveSettings,
  useSettings,
  type Editable,
  type LastApply,
} from "./queries";

/** Where a save is. */
export type Phase =
  | { at: "idle" }
  | { at: "saving" }
  | { at: "restarting"; revision: number; since: number; sent: Drafts }
  | { at: "applied"; revision: number; warnings: string[] }
  | { at: "later"; revision: number }
  | { at: "rolledBack"; message: string; sent: Drafts }
  | { at: "problems"; count: number }
  | { at: "password"; message: string }
  | { at: "stale" }
  | { at: "failed"; message: string };

/** Where a restart stands once the hub's `last_apply` reports on the saved revision. */
function outcome(phase: Phase, last: LastApply | null | undefined): Phase {
  if (phase.at !== "restarting" || !last || last.state === "restarting") return phase;
  if (last.undone_revision === phase.revision)
    return { at: "rolledBack", message: last.message ?? "", sent: phase.sent };
  if ((last.revision ?? 0) >= phase.revision && last.state === "applied")
    return { at: "applied", revision: phase.revision, warnings: last.warnings ?? [] };
  return phase;
}

/** The save of the page. `onSent` drops the saved changes; `onProblems` marks fields. */
export function useApply({
  editable,
  onSent,
  onRestore,
  onProblems,
}: {
  editable: Editable | null | undefined;
  onSent: (sent: Drafts) => void;
  onRestore: (sent: Drafts) => void;
  onProblems: (byPath: Record<string, string>) => void;
}) {
  const [started, setPhase] = useState<Phase>({ at: "idle" });
  const save = useSaveSettings();
  // Every settings observer shares one cache entry: read the answer, then poll only while the
  // restart has not reported yet.
  const current = useSettings();
  const phase = outcome(started, current.data?.editable?.last_apply);
  useSettings(phase.at === "restarting");

  // A change the hub rolled back after its restart comes back to the page to be fixed.
  const undone = phase.at === "rolledBack" && started.at === "restarting" ? started.sent : null;
  useEffect(() => {
    if (undone) onRestore(undone);
  }, [undone, onRestore]);

  const submit = (drafts: Drafts, password?: string) => {
    if (!editable) return;
    onProblems({});
    setPhase({ at: "saving" });
    save.mutate(
      {
        base_revision: editable.revision,
        changes: patchOf(drafts),
        password: password || undefined,
      },
      {
        onSuccess: (saved) => {
          onSent(drafts);
          if (saved.restarting) {
            setPhase({
              at: "restarting",
              revision: saved.revision,
              since: Date.now(),
              sent: drafts,
            });
          } else {
            setPhase({ at: "later", revision: saved.revision });
          }
        },
        onError: (error) => {
          if (isRolledBack(error)) {
            setPhase({ at: "rolledBack", message: error.message, sent: drafts });
          } else if (isStale(error)) {
            setPhase({ at: "stale" });
          } else if (error instanceof ApiError && error.code === "invalid") {
            onProblems(Object.fromEntries(error.issues.map((i) => [i.path, i.message])));
            setPhase({ at: "problems", count: error.issues.length });
          } else if (error instanceof ApiError && (error.status === 403 || error.status === 429)) {
            setPhase({ at: "password", message: error.message });
          } else {
            setPhase({ at: "failed", message: error.message });
          }
        },
      },
    );
  };

  return { phase, submit, reset: () => setPhase({ at: "idle" }) };
}
