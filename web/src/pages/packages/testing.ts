/** Test data for the packages area. */
import type { Schemas } from "../../api/client";

export { mockApi, renderAt } from "../incidents/testing";
export { host } from "../hosts/testing";

const now = new Date().toISOString();
const later = new Date(Date.now() + 10 * 60_000).toISOString();
const HASH = "a".repeat(64);

/** Packages on, with room in the store and one owner key. */
export function status(over: Partial<Schemas["PackagesStatusDto"]> = {}) {
  return {
    enabled: true,
    approval_window_secs: 600,
    artifact_count: 1,
    max_artifact_bytes: 100 * 1024 * 1024,
    max_store_bytes: 1024 * 1024 * 1024,
    used_store_bytes: 3 * 1024 * 1024,
    owner_keys: [{ id: "0123456789abcdef", label: "owner laptop" }],
    revoked: [],
    ...over,
  } satisfies Schemas["PackagesStatusDto"];
}

/** An imported package. */
export function pkg(over: Partial<Schemas["PackageDto"]> = {}): Schemas["PackageDto"] {
  return {
    name: "backup-tools",
    version: "1.2.0",
    key_id: "0123456789abcdef",
    signer_label: "owner laptop",
    archive_sha256: HASH,
    archive_size: 3 * 1024 * 1024,
    imported_at: now,
    already_imported: false,
    ...over,
  };
}

/** A package with the hosts that have it. */
export function detail(
  over: Partial<Schemas["PackageDetailDto"]> = {},
): Schemas["PackageDetailDto"] {
  return {
    ...pkg(),
    file_status: "ready",
    hosts: [{ host_id: "id-nas", host_name: "nas", observed_at: now, status: "active" }],
    signature_toml: 'format = 1\nalgorithm = "ed25519"\n',
    ...over,
  };
}

/** A host's installed copy, skills off. */
export function copy(over: Partial<Schemas["HostPackageDto"]> = {}): Schemas["HostPackageDto"] {
  return {
    name: "backup-tools",
    version: "1.2.0",
    key_id: "0123456789abcdef",
    key_state: "trusted",
    status: "active",
    archive_sha256: HASH,
    installed_at: now,
    observed_at: now,
    observed_by: "job",
    privilege_boundary: "in_effect",
    skills: ["backup.run", "backup.verify"],
    skills_enabled: false,
    skills_live: true,
    skills_off_reason: null,
    ...over,
  };
}

/** One host's attempt. */
export function target(over: Partial<Schemas["InstallTargetDto"]> = {}) {
  return {
    id: "t-1",
    host_id: "id-nas",
    host_name: "nas",
    attempt: 1,
    status: "succeeded",
    plan_hash: "b".repeat(64),
    expires_at: later,
    queued_at: now,
    started_at: now,
    finished_at: now,
    outputs_confirmed: true,
    privilege_boundary: "in_effect",
    failure: null,
    ...over,
  } satisfies Schemas["InstallTargetDto"];
}

/** A job with the given attempts. */
export function job(
  targets: Schemas["InstallTargetDto"][],
  over: Partial<Schemas["InstallJobDto"]> = {},
): Schemas["InstallJobDto"] {
  return {
    id: "job-1",
    kind: "install",
    name: "backup-tools",
    version: "1.2.0",
    archive_sha256: HASH,
    key_id: "0123456789abcdef",
    job_plan_hash: "c".repeat(64),
    requested_by: "acct-1",
    created_at: now,
    status: "succeeded",
    targets,
    ...over,
  };
}

/** The hub's plan for `hosts`. */
export function plan(hosts: string[]): Schemas["InstallPlanDto"] {
  return {
    kind: "install",
    name: "backup-tools",
    version: "1.2.0",
    archive_sha256: HASH,
    key_id: "0123456789abcdef",
    signer_label: "owner laptop",
    job_plan_hash: "d".repeat(64),
    targets: hosts.map((h) => ({
      host_id: `id-${h}`,
      host_name: h,
      availability: "available",
      availability_reason: null,
      availability_text: "available",
      plan_hash: "e".repeat(64),
      installed: null,
      warnings: [],
    })),
  };
}
