/**
 * How the hub itself is, above the settings so it is never hidden: whether it is ready, how the
 * last settings change went, and the hub's own open advisories (a backup that failed, a chat
 * gateway that is down). Host advisories live with their hosts and on Attention.
 */
import { Link } from "react-router";
import { Panel, Tag } from "../../ui/kit";
import { PopOnChange } from "../../ui/PopOnChange";
import { relative } from "../incidents/Time";
import type { Phase } from "./apply";
import { useAdvisories, useReady, type LastApply } from "./queries";
import styles from "./Settings.module.css";

type Health = { tone: "sage" | "ochre" | "red" | "blue"; tag: string; text: string };

function health(
  ready: { ready: boolean; reasons?: Record<string, string> | null } | undefined,
  last: LastApply | null | undefined,
  advisories: ReadonlyArray<{ title: string }>,
  restarting: boolean,
): Health {
  if (restarting)
    return {
      tone: "blue",
      tag: "Restarting",
      text: "The hub is starting again with the saved change.",
    };
  if (ready && !ready.ready) {
    const why = Object.values(ready.reasons ?? {}).join(" ");
    return { tone: "red", tag: "Not ready", text: why || "The hub reports that it is not ready." };
  }
  if (last?.state === "rolled_back") {
    return {
      tone: "red",
      tag: "Change undone",
      text: `The last change was rolled back ${relative(last.at)}: ${last.message ?? "the hub could not use it"}.`,
    };
  }
  if (advisories.length > 0) {
    const first = advisories[0]?.title ?? "";
    const more = advisories.length > 1 ? ` and ${advisories.length - 1} more` : "";
    return { tone: "ochre", tag: "Needs a look", text: `${first}${more}.` };
  }
  const when = last?.at ? ` Last change applied ${relative(last.at)}.` : "";
  return {
    tone: "sage",
    tag: "Healthy",
    text: `The hub is ready and has nothing to report.${when}`,
  };
}

/** Findings a setting on this page fixes, and the card that fixes it. */
const FIXES: Readonly<Record<string, { to: string; verb: string }>> = {
  heartbeat_missing: { to: "/settings/sources#heartbeat", verb: "Set it up" },
  triage_degraded: { to: "/settings/models#triage", verb: "Open triage" },
};

/** The strip. */
export function HealthStrip({ last, phase }: { last: LastApply | null | undefined; phase: Phase }) {
  const ready = useReady();
  const advisories = useAdvisories();
  const own = (advisories.data ?? []).filter((a) => !a.host_id);
  const h = health(ready.data, last, own, phase.at === "restarting");
  const fix = own[0] ? FIXES[own[0].kind] : undefined;
  const loaded =
    Boolean(ready.data || ready.isError) && Boolean(advisories.data || advisories.isError);
  return (
    <Panel
      level={h.tone === "red" ? 2 : 1}
      className={styles.strip}
      aria-label="How the hub is"
      aria-busy={loaded ? undefined : true}
    >
      <div className={styles.stripLine} data-tone={loaded ? h.tone : undefined}>
        {loaded && (
          <>
            <PopOnChange value={h.tag}>
              <Tag
                tone={h.tone}
                icon={h.tone === "sage" ? "health" : h.tone === "blue" ? "running" : "alert"}
              >
                {h.tag}
              </Tag>
            </PopOnChange>
            <span className={styles.stripText} role="status">
              <span key={h.text} className={styles.fadeIn}>
                {h.text}
              </span>
            </span>
            <span className={styles.stripAction}>
              {h.tag === "Needs a look" && (
                <Link to={fix?.to ?? "/attention"} className={styles.textLink}>
                  {fix?.verb ?? `See ${own.length === 1 ? "it" : `all ${own.length}`}`}
                </Link>
              )}
            </span>
          </>
        )}
      </div>
    </Panel>
  );
}
