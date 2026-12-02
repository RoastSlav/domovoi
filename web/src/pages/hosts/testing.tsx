/** Test data for the hosts area. */
import type { Schemas } from "../../api/client";

export { mockApi, renderAt } from "../incidents/testing";

const now = new Date().toISOString();

/** A connected host with nothing open, overridable per test. */
export function host(name: string, over: Partial<Schemas["HostDto"]> = {}): Schemas["HostDto"] {
  return {
    id: `id-${name}`,
    name,
    kind: "remote",
    connected: true,
    agent_enrolled: true,
    version: "0.0.10",
    connected_since: now,
    last_seen: null,
    outdated: false,
    protocol_state: "compatible",
    reported_protocol: null,
    hub_protocol: "1.2",
    reported_release: null,
    incompatible_since: null,
    open_incidents: 0,
    first_scan_waiting: 0,
    profile_collected_at: null,
    icon: "server",
    icon_choice: null,
    ...over,
  };
}

/** A helper with no key: read-only checks. */
export const noHelper = {
  host: "nas",
  helper: { state: "absent", ops: [], reason: null },
  received_key: null,
  pin: null,
  key_state: "no_helper",
  attestation: {
    state: "unverified",
    reason: "key_not_pinned",
    helper_reason: null,
    unsigned_hint: null,
    checked_at: null,
  },
  verified: null,
};

/** The invite the hub hands back for `name`. */
export function invite(name: string): Schemas["InviteDto"] {
  return {
    host_id: `id-${name}`,
    token: "tok-secret-123",
    expires_at: new Date(Date.now() + 15 * 60_000).toISOString(),
    fingerprint: "2E:52:B0",
    command: `domovoi agent enroll --hub wss://hub.lan:7421/ --token tok-secret-123 --fingerprint 2E:52:B0 --name ${name}`,
    warning: null,
  };
}
