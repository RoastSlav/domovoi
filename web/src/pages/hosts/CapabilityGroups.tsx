/**
 * What a host can do, grouped so a shared reason is said once: everything available first, then
 * each reason something is not, with the capabilities it covers. The unavailable groups stay
 * folded until opened, so the short answer comes first.
 */
import { useState } from "react";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Button, Chip, StatusText } from "../../ui/kit";
import { useRevealOnOpen } from "../../ui/reveal";
import { capabilityLook } from "./tone";
import styles from "./HostPage.module.css";

type Capability = Schemas["CapabilityDto"];

const ORDER = [
  "unavailable",
  "not_allowed_on_host",
  "disabled_by_hub",
  "host_absent",
  "host_incompatible",
  "host_unknown",
  "not_installed",
];

/** One reason and the capabilities that share it. */
type Group = { state: string; reason: string; items: Capability[] };

/** Groups the capabilities that are not available by state, then by their sentence. */
function groupsOf(entries: readonly Capability[]): Group[] {
  const groups = new Map<string, Group>();
  for (const c of entries) {
    if (c.state === "available") continue;
    const key = `${c.state}|${c.describe}`;
    const group = groups.get(key) ?? { state: c.state, reason: c.describe, items: [] };
    group.items.push(c);
    groups.set(key, group);
  }
  const rank = (s: string) => (ORDER.indexOf(s) + 99) % 99;
  return [...groups.values()].sort(
    (a, b) => rank(a.state) - rank(b.state) || b.items.length - a.items.length,
  );
}

/** The grouped capabilities. */
export function CapabilityGroups({ entries }: { entries: readonly Capability[] }) {
  const [open, setOpen] = useState(false);
  // Opening the reasons scrolls the panel's bottom up to the window's bottom.
  const root = useRevealOnOpen<HTMLDivElement>(open, true);
  const available = entries.filter((c) => c.state === "available");
  const groups = groupsOf(entries);
  const hidden = entries.length - available.length;
  return (
    <div ref={root} className={styles.capGroups}>
      <div className={styles.capGroup}>
        <StatusText tone="sage" icon="ok">
          {available.length} available
        </StatusText>
        <div className={styles.chips}>
          {available.map((c) => (
            <Chip key={c.contract}>{c.title}</Chip>
          ))}
        </div>
      </div>
      {hidden > 0 && (
        <>
          <Button variant="link" aria-expanded={open} onClick={() => setOpen(!open)}>
            {open ? "Hide what is not available" : `Show why ${hidden} are not available`}
          </Button>
          <Collapse open={open}>
            <div className={styles.capGroups}>
              {groups.map((g) => {
                const look = capabilityLook(g.state);
                return (
                  <div key={`${g.state}|${g.reason}`} className={styles.capGroup}>
                    <StatusText tone={look.tone} icon={look.icon}>
                      {look.label} · {g.items.length}
                    </StatusText>
                    <span className={styles.soft}>{g.reason}</span>
                    <div className={styles.chips}>
                      {g.items.map((c) => (
                        <Chip key={c.contract}>{c.title}</Chip>
                      ))}
                    </div>
                  </div>
                );
              })}
            </div>
          </Collapse>
        </>
      )}
    </div>
  );
}
