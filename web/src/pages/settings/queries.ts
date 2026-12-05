/**
 * Loads and saves the hub's settings through the typed client, with what the page shows beside
 * them: the schema (defaults and descriptions), open advisories, readiness, the digest and the
 * release check. Nothing here has a live topic, so it is read on focus and on modest polls.
 */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, ApiError, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";

export type SettingsDto = Schemas["SettingsDto"];
export type Editable = Schemas["EditableSettings"];
export type LastApply = Schemas["LastApplyDto"];

const settingsKey = ["settings"] as const;

/** The settings. While a restart is under way this polls every second until it reports. */
export function useSettings(polling = false) {
  return useQuery({
    queryKey: [...settingsKey, "current"],
    queryFn: () => unwrap(api.GET("/api/v1/settings")),
    refetchInterval: polling ? 1000 : false,
    retry: polling ? false : 3,
  });
}

/** This month's model use by day and by model; read again every minute while shown. */
export function useUsage() {
  return useQuery({
    queryKey: [...settingsKey, "usage"],
    queryFn: () => unwrap(api.GET("/api/v1/settings/usage")),
    refetchInterval: 60_000,
  });
}

/** The JSON Schema of `hub.toml`: defaults and descriptions. It never changes while running. */
export function useSchema() {
  return useQuery({
    queryKey: [...settingsKey, "schema"],
    queryFn: () => unwrap(api.GET("/api/v1/settings/schema")),
    staleTime: Infinity,
  });
}

/** Saves `changes` on top of `revision`; the password goes along only when asked for. */
export function useSaveSettings() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (body: {
      base_revision: number;
      changes: Record<string, unknown>;
      password?: string;
    }) => unwrap(api.PATCH("/api/v1/settings", { body: body as Schemas["SettingsPatch"] })),
    onSettled: () => void client.invalidateQueries({ queryKey: settingsKey }),
  });
}

/** Whether a failed save is a stale revision (someone saved elsewhere). */
export const isStale = (error: unknown) => error instanceof ApiError && error.status === 409;

/** Whether a failed save was saved and then rolled back by the hub. */
export const isRolledBack = (error: unknown) =>
  error instanceof ApiError && error.code === "apply_failed";

/** Open advisories (hub and hosts); the strip shows the hub's own. */
export function useAdvisories() {
  return useQuery({
    queryKey: [...keys.advisories, "open"],
    queryFn: () => unwrap(api.GET("/api/v1/advisories")),
    refetchInterval: 30_000,
  });
}

/** Whether the hub is ready. A 503 is a normal answer here, with the same body. */
export function useReady() {
  return useQuery({
    queryKey: [...settingsKey, "ready"],
    refetchInterval: 30_000,
    queryFn: async (): Promise<Schemas["ReadyzBody"]> => {
      const { data, error } = await api.GET("/readyz");
      const body = data ?? error;
      if (!body) throw new Error("the hub did not say whether it is ready");
      return body as Schemas["ReadyzBody"];
    },
  });
}

/** A connection test with the values as edited (nothing is saved). */
export function useConnectionTest(
  kind: "discord" | "discord-webhook" | "telegram" | "heartbeat" | "llm",
) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (body: { changes: Record<string, unknown>; slot?: string; password?: string }) => {
      const sent = { body: body as Schemas["TestRequest"] };
      if (kind === "discord") return unwrap(api.POST("/api/v1/settings/test/discord", sent));
      if (kind === "discord-webhook")
        return unwrap(api.POST("/api/v1/settings/test/discord-webhook", sent));
      if (kind === "telegram") return unwrap(api.POST("/api/v1/settings/test/telegram", sent));
      if (kind === "heartbeat") return unwrap(api.POST("/api/v1/settings/test/heartbeat", sent));
      return unwrap(api.POST("/api/v1/settings/test/llm", sent));
    },
    // By the time the model answers, the hub has read the provider's prices: show them.
    onSettled: () => {
      if (kind === "llm") void client.invalidateQueries({ queryKey: [...settingsKey, "usage"] });
    },
  });
}

/** A test message to one outgoing webhook, with the values as edited (nothing is saved). */
export function useNotifierTest(name: string) {
  return useMutation({
    mutationFn: (body: { changes: Record<string, unknown>; password?: string }) =>
      unwrap(
        api.POST("/api/v1/settings/test/notifier/{name}", {
          params: { path: { name } },
          body: body as Schemas["TestRequest"],
        }),
      ),
  });
}

/** The models a provider offers, with the values as edited. */
export function useModelList() {
  return useMutation({
    mutationFn: (body: { changes: Record<string, unknown>; slot: string; password?: string }) =>
      unwrap(api.POST("/api/v1/settings/models", { body: body as Schemas["TestRequest"] })),
  });
}

/** What the next digest says. */
export function useDigestPreview(enabled: boolean) {
  return useQuery({
    queryKey: [...settingsKey, "digest"],
    queryFn: () => unwrap(api.GET("/api/v1/digest/preview")),
    enabled,
  });
}

/** Sends the digest now through the configured notifier. */
export function useSendDigest() {
  return useMutation({ mutationFn: () => unwrap(api.POST("/api/v1/digest/send")) });
}

/** The release check. */
export function useUpdate() {
  return useQuery({
    queryKey: [...settingsKey, "update"],
    queryFn: () => unwrap(api.GET("/api/v1/system/update")),
  });
}

/** Asks the hub to check for a release now. */
export function useCheckUpdate() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => unwrap(api.POST("/api/v1/system/update/check")),
    onSuccess: (data) => client.setQueryData([...settingsKey, "update"], data),
  });
}

/** The newest backup entries in the audit log (the hub has no backup API). */
export function useBackups() {
  return useQuery({
    queryKey: [...keys.audit, "backups"],
    queryFn: () =>
      unwrap(api.GET("/api/v1/audit", { params: { query: { group: "backup", limit: 5 } } })),
  });
}
