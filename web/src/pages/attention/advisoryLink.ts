/**
 * Where an advisory is dealt with: the operation a dead task belonged to, the settings card that
 * fixes a hub finding, or the host a host finding is about.
 */

/** Hub findings a setting fixes, and the card that fixes it. */
export const SETTINGS_FIXES: Readonly<Record<string, { to: string; verb: string }>> = {
  heartbeat_missing: { to: "/settings/sources#heartbeat", verb: "Set it up" },
  triage_degraded: { to: "/settings/models#triage", verb: "Open triage" },
  backup_failed: { to: "/settings/data#backups", verb: "Open backups" },
  stored_secret_unreadable: { to: "/settings/data#secrets", verb: "Open secrets" },
  delivery_failed: { to: "/settings/notifications", verb: "Open notifications" },
  chat_gateway_down: { to: "/settings/notifications#discord", verb: "Open Discord" },
};

/** The operation a dead-task advisory names (`… on operation:<id>: …`), if any. */
export function deadTaskOperation(detail: string): string | null {
  return /\bon operation:([0-9a-f-]{36})\b/i.exec(detail)?.[1] ?? null;
}

/** Where Open goes for `advisory`; `host` is the host's name when it is about one. */
export function advisoryLink(
  advisory: { kind: string; detail: string },
  host: string | null | undefined,
): string {
  if (advisory.kind === "effect_dead") {
    const operation = deadTaskOperation(advisory.detail);
    if (operation) return `/operations/${operation}`;
  }
  if (host) return `/hosts/${encodeURIComponent(host)}`;
  return SETTINGS_FIXES[advisory.kind]?.to ?? "/settings";
}
