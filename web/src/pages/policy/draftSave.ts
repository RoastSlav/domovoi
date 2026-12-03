/**
 * Saving the draft. Every save previews the rules first, so problems come back as the hub's own
 * sentences per rule before anything is written. A save that creates, edits, unlocks or removes
 * a locked prohibition also needs the password and the preview's hash, measured against the
 * same base, which is how the hub knows the owner saw exactly these rules.
 */
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { api, ApiError, unwrap } from "../../api/client";
import { keys } from "../../api/events";
import type { Rule } from "./queries";

/** A save: the whole rule set, the draft revision it replaces (null creates one), the password. */
export type Save = {
  rules: Rule[];
  base: number | null;
  /** Needed when the save touches a locked prohibition. */
  password?: string;
};

/** Problems the preview found, as one error the page shows next to Save. */
export function problemsError(problems: { rule?: string | null; message: string }[]): ApiError {
  const text = problems.map((p) => (p.rule ? `${p.rule}: ${p.message}` : p.message)).join("; ");
  return new ApiError(400, "invalid", text);
}

/** Saves the draft: preview, stop on problems, then write. */
export function useSaveRules() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: async ({ rules, base, password }: Save) => {
      const preview = await unwrap(
        api.POST("/api/v1/policy/preview", { body: { rules, base_revision: base } }),
      );
      if (preview.validation.length > 0) throw problemsError(preview.validation);
      const locked = preview.locked_changes.length > 0;
      return unwrap(
        api.PUT("/api/v1/policy/draft", {
          body: {
            rules,
            base_revision: base,
            password: locked ? (password ?? null) : null,
            preview_hash: locked ? preview.preview_hash : null,
          },
        }),
      );
    },
    onSettled: () => client.invalidateQueries({ queryKey: keys.policy }),
  });
}
