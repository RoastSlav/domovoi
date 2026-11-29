/**
 * Whether the hub asks for the password again to create or widen a known condition for
 * `check`: the security checks and `kernel.errors` (a rule for one silences logins,
 * listeners or kernel faults). Mirrors `rules_scope::is_guarded` in the hub.
 */
export function isGuardedCheck(check: string): boolean {
  const name = check.trim();
  return name.startsWith("security.") || name === "kernel.errors";
}
