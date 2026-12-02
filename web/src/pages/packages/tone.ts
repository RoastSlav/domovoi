/**
 * Words, tones and icons for packages: install jobs and each host's attempt, a host's installed
 * copy and how its agent treats the signer. Every packages view reads them from here.
 */
import type { Schemas } from "../../api/client";
import type { Look } from "../operations/tone";

type Job = Schemas["InstallJobDto"];
type Target = Schemas["InstallTargetDto"];

/** The statuses after which a host's attempt does nothing more. */
const TARGET_DONE = ["succeeded", "failed", "not_run", "outcome_unknown", "cancelled"];

/** Whether a host's attempt has finished. */
export function targetDone(status: string): boolean {
  return TARGET_DONE.includes(status);
}

/** Each host's latest attempt, in the order hosts first appear. */
export function latestTargets(job: Job): Target[] {
  const latest = new Map<string, Target>();
  for (const t of job.targets) {
    const seen = latest.get(t.host_id);
    if (!seen || t.attempt >= seen.attempt) latest.set(t.host_id, t);
  }
  return [...latest.values()];
}

/** Whether any host of the job is still queued or at work. */
export function jobActive(job: Job): boolean {
  return latestTargets(job).some((t) => !targetDone(t.status));
}

/** Install or uninstall, as a verb for a heading. */
export function kindWord(kind: string): string {
  return kind === "uninstall" ? "Uninstall" : "Install";
}

/** A job's overall state. */
export function jobLook(job: Job): Look {
  if (jobActive(job)) return { label: "Running", tone: "blue", icon: "running" };
  switch (job.status) {
    case "succeeded":
      return { label: "Done", tone: "sage", icon: "ok" };
    case "partial":
      return { label: "Done on some hosts", tone: "ochre", icon: "alert" };
    case "failed": {
      const latest = latestTargets(job);
      if (latest.every((t) => t.status === "cancelled")) {
        return { label: "Cancelled", tone: "soft", icon: "close" };
      }
      if (latest.every((t) => t.status === "not_run" || t.status === "cancelled")) {
        return { label: "Not run", tone: "ochre", icon: "close" };
      }
      return { label: "Failed", tone: "red", icon: "alert" };
    }
    default:
      return { label: job.status, tone: "soft", icon: "info" };
  }
}

/** One host's attempt. */
export function targetLook(status: string): Look {
  switch (status) {
    case "queued":
      return { label: "Waiting for the host", tone: "soft", icon: "clock" };
    case "transferring":
      return { label: "Sending the package", tone: "blue", icon: "running" };
    case "dispatched":
      return { label: "Installing", tone: "blue", icon: "running" };
    case "succeeded":
      return { label: "Done", tone: "sage", icon: "ok" };
    case "failed":
      return { label: "Failed", tone: "red", icon: "alert" };
    case "not_run":
      return { label: "Not run", tone: "ochre", icon: "close" };
    case "outcome_unknown":
      return { label: "Outcome unknown", tone: "ochre", icon: "question" };
    case "cancelled":
      return { label: "Cancelled", tone: "soft", icon: "close" };
    default:
      return { label: status.replaceAll("_", " "), tone: "soft", icon: "info" };
  }
}

/** What a person may do with a host's latest attempt, by the hub's rules. */
export function targetActions(status: string): { retry: boolean; cancel: boolean } {
  return {
    retry: ["failed", "not_run", "outcome_unknown"].includes(status),
    cancel: status === "queued",
  };
}

/** A host's installed copy. */
export function copyLook(status: string): Look {
  switch (status) {
    case "active":
      return { label: "Installed", tone: "sage", icon: "ok" };
    case "disabled_untrusted_key":
      return { label: "Off: signer not trusted", tone: "red", icon: "shield" };
    case "missing_files":
      return { label: "Files missing", tone: "red", icon: "alert" };
    default:
      return { label: status.replaceAll("_", " "), tone: "soft", icon: "info" };
  }
}

/** Whether a copy's skills run, are off, or are unknown (the agent last said so, offline now). */
export function skillsLook(copy: Schemas["HostPackageDto"]): Look {
  if (copy.skills.length === 0) return { label: "No skills", tone: "soft", icon: "info" };
  if (copy.skills_enabled) {
    return copy.skills_live === false
      ? { label: "Skills on, when last seen", tone: "soft", icon: "clock" }
      : { label: "Skills on", tone: "ochre", icon: "play" };
  }
  return { label: "Skills off", tone: "soft", icon: "pause" };
}

/** How the agent treats the signing key now. */
export function keyLook(state: string): Look {
  switch (state) {
    case "trusted":
      return { label: "Signer trusted", tone: "sage", icon: "verified" };
    case "revoked":
      return { label: "Signer revoked", tone: "red", icon: "shield" };
    default:
      return { label: "Signer unknown to the host", tone: "ochre", icon: "shield" };
  }
}

/** A size in bytes, such as "3.2 MB". */
export function bytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = n / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value < 10 ? value.toFixed(1) : Math.round(value)} ${units[unit]}`;
}

/** A digest shortened for a line of text; the full one sits behind a copy button. */
export function shortHash(hash: string): string {
  return hash.length > 16 ? `${hash.slice(0, 12)}…` : hash;
}

/** A package's display name with its version. */
export function packageLabel(p: { name: string; version: string }): string {
  return `${p.name} ${p.version}`;
}
