/**
 * How far a fact can be relied on, at a glance: three steps filled in the trust's colour, the
 * word for it, and when the fact was last known to hold.
 */
import type { Schemas } from "../../api/client";
import { Time } from "../incidents/Time";
import { lastHeld, trustOf } from "./tone";
import known from "./Known.module.css";

/** The meter for one fact. */
export function TrustMeter({ fact }: { fact: Schemas["KnowledgeFactDto"] }) {
  const trust = trustOf(fact);
  return (
    <span className={known.trust} data-tone={trust.tone}>
      <span className={known.pips} aria-hidden="true">
        {[1, 2, 3].map((step) => (
          <i key={step} data-on={step <= trust.level || undefined} />
        ))}
      </span>
      <span className={known.trustWords}>
        <span className={known.trustLabel}>{trust.label}</span>
        <small>
          <Time at={lastHeld(fact)} />
        </small>
      </span>
    </span>
  );
}
