/**
 * The helper's trust on one host: what the hub verified, apart from what the agent says. Pinning
 * the key needs the password and the whole fingerprint typed out, never a click-through.
 */
import { useState, type FormEvent } from "react";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Button, Panel, SectionHeading, StatusText } from "../../ui/kit";
import { LoadError, Loading } from "../../ui/states";
import { Result } from "../incidents/Result";
import { Time } from "../incidents/Time";
import { useHelper, useHostCommands } from "./queries";
import { helperLook } from "./tone";
import styles from "./HostPage.module.css";

const REASONS: Record<string, string> = {
  key_not_pinned: "Its key is not pinned yet.",
  key_mismatch: "It answered with a different key than the pinned one.",
  attestation_missing: "It has not answered since the key was pinned.",
  attestation_stale: "Its last answer is too old.",
  signature_invalid: "Its answer was not signed by the pinned key.",
  report_incomplete: "Its answer left something out.",
  generation_regressed: "Its answer was older than one already seen.",
  path_uncovered: "A management path is not covered by its exclusions.",
  confirmation_stale: "A management path confirmation is too old.",
};

/** What the helper said it left out, from the token it signed. */
const HELPER_REASONS: Record<string, string> = {
  state_missing: "its state file is missing",
  state_corrupt: "its state file is damaged",
  state_key_mismatch: "its state file belongs to another key",
  config_invalid: "a value in helper.toml is not valid",
  config_unreadable: "helper.toml or agent.toml cannot be read",
  rules_unreadable: "it could not read the routing rules",
  table_unreadable: "it could not read a routing table",
  addresses_unreadable: "it could not read the interface addresses",
  lookup_failed: "a route lookup failed",
  route_read_partial: "a routing read came back incomplete",
  route_unrepresentable:
    "this host's routing has something it cannot describe, such as a hub on the same machine",
  state_write_failed: "it could not save its state",
  report_too_large: "its report would be too large",
};

type Mode = "pin" | "unpin" | null;

/** The helper panel. */
export function HelperPanel({ name, connected }: { name: string; connected: boolean }) {
  const helper = useHelper(name);
  const { pin, unpin, recheck } = useHostCommands(name);
  const [mode, setMode] = useState<Mode>(null);
  const [shown, setShown] = useState<Exclude<Mode, null>>("pin");
  if (mode && mode !== shown) setShown(mode);
  const [typed, setTyped] = useState("");
  const [password, setPassword] = useState("");

  if (helper.isPending) return <Loading label="Reading the helper" />;
  if (helper.isError)
    return <LoadError error={helper.error} onRetry={() => void helper.refetch()} />;
  const h: Schemas["HelperDto"] = helper.data;
  const look = helperLook(h);
  const reset = () => [pin, unpin, recheck].forEach((m) => m.reset());
  const pinMissing = !typed.replace(/\s/g, "")
    ? "Type the whole fingerprint."
    : !password
      ? "Enter your password."
      : undefined;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    reset();
    if (shown === "pin") {
      if (pinMissing) return;
      pin.mutate({ fingerprint: typed, password }, { onSuccess: () => setMode(null) });
    } else if (password) {
      unpin.mutate(password, { onSuccess: () => setMode(null) });
    }
  };

  return (
    <section aria-labelledby="helper-title">
      <SectionHeading id="helper-title" note="what the hub verified, not what the agent says">
        Helper
      </SectionHeading>
      <Panel level={h.key_state === "changed" ? 2 : 1} className={styles.card}>
        <p className={styles.meta}>
          <StatusText tone={look.tone} icon={look.icon}>
            {look.label}
          </StatusText>
          <span className={styles.soft}>{look.sub}</span>
        </p>
        {h.key_state !== "no_helper" && h.attestation.reason && (
          <p>
            {REASONS[h.attestation.reason] ?? h.attestation.reason}
            {h.attestation.helper_reason && (
              <>
                {" "}
                The helper says{" "}
                {HELPER_REASONS[h.attestation.helper_reason] ?? (
                  <code>{h.attestation.helper_reason}</code>
                )}
                .
              </>
            )}
          </p>
        )}
        <dl className={styles.factGrid}>
          {h.received_key && (
            <div>
              <dt>Key it holds</dt>
              <dd>
                <code>{h.received_key.fingerprint_groups}</code>
                <small>Compare with `domovoi helper fingerprint` on the host.</small>
              </dd>
            </div>
          )}
          {h.pin && (
            <div>
              <dt>Pinned</dt>
              <dd>
                <Time at={h.pin.pinned_at} />
              </dd>
            </div>
          )}
          {h.attestation.checked_at && (
            <div>
              <dt>Last checked</dt>
              <dd>
                <Time at={h.attestation.checked_at} />
              </dd>
            </div>
          )}
          <div>
            <dt>The agent says</dt>
            <dd>
              Helper {h.helper.state}
              {h.helper.reason ? `: ${h.helper.reason}` : ""}
              <small>Unverified: the agent could invent this.</small>
            </dd>
          </div>
        </dl>
        {h.key_state !== "no_helper" && (
          <div className={styles.controlRow}>
            {h.received_key && (
              <Button
                icon="key"
                aria-expanded={mode === "pin"}
                onClick={() => {
                  reset();
                  setMode(mode === "pin" ? null : "pin");
                }}
              >
                {h.pin ? "Pin the new key…" : "Pin this key…"}
              </Button>
            )}
            {h.pin && (
              <Button
                aria-expanded={mode === "unpin"}
                onClick={() => {
                  reset();
                  setMode(mode === "unpin" ? null : "unpin");
                }}
              >
                Unpin…
              </Button>
            )}
            <Button
              icon="verified"
              onClick={() => {
                reset();
                recheck.mutate();
              }}
              disabledReason={
                !connected
                  ? "The host is not connected."
                  : recheck.isPending
                    ? "Asking…"
                    : undefined
              }
            >
              Check now
            </Button>
          </div>
        )}
        <Collapse open={mode !== null}>
          <form
            className={styles.form}
            onSubmit={submit}
            aria-label={shown === "pin" ? "Pin the helper key" : "Unpin the helper key"}
          >
            {shown === "pin" ? (
              <label className={styles.field}>
                <span>Type the whole fingerprint the host prints</span>
                <input
                  className={styles.mono}
                  value={typed}
                  autoComplete="off"
                  spellCheck={false}
                  onChange={(e) => setTyped(e.target.value)}
                />
                <small>Spaces and case do not matter. It must match the key the hub holds.</small>
              </label>
            ) : (
              <p>
                Unpinning stops trusting this helper; blocks on this host stop until a key is pinned
                again.
              </p>
            )}
            <label className={styles.field}>
              <span>Your password</span>
              <input
                type="password"
                autoComplete="current-password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
              />
            </label>
            <div className={styles.formActions}>
              <Button
                type="submit"
                variant={shown === "pin" ? "primary" : "danger"}
                disabledReason={
                  pin.isPending || unpin.isPending
                    ? "Saving…"
                    : shown === "pin"
                      ? pinMissing
                      : password
                        ? undefined
                        : "Enter your password."
                }
              >
                {shown === "pin" ? "Pin the key" : "Unpin the key"}
              </Button>
              <Button variant="link" onClick={() => setMode(null)}>
                Cancel
              </Button>
            </div>
          </form>
        </Collapse>
        <div aria-live="polite">
          <Result of={pin} success="Pinned. The helper is checked again shortly." />
          <Result of={unpin} success="Unpinned." />
          <Result
            of={recheck}
            success="Asked. Nothing is asked when no key is pinned; read the result above in a moment."
          />
        </div>
      </Panel>
    </section>
  );
}
