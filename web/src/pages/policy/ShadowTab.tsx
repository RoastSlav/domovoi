/**
 * Shadow: decisions the hub recorded next to the real ones, to see what rules would do before
 * trusting them. It says whether the recorder runs and what it saw in the last day, replays a
 * draft or a version over the record, and lists recorded decisions (newest first) that open
 * into both decisions in full. Nothing here enforces anything.
 */
import { useState } from "react";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Checkbox, Select } from "../../ui/fields";
import { Icon } from "../../ui/icons";
import { Button, Panel, RowButton, SectionHeading, Tag } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { everyHost, hostOption } from "../hosts/options";
import { relative, Time } from "../incidents/Time";
import { useShadow } from "./queries";
import { ShadowDetail } from "./ShadowDetail";
import { ShadowReplay } from "./ShadowReplay";
import { outcomeLook, recordLook, recordReasonWord } from "./tone";
import type { Names } from "./words";
import styles from "./Policy.module.css";

type Overview = Schemas["PolicyOverviewDto"];
type Host = Schemas["HostDto"];

/** The tab. */
export function ShadowTab({
  overview,
  names,
  hosts,
}: {
  overview: Overview;
  names: Names;
  hosts: readonly Host[];
}) {
  const [host, setHost] = useState("");
  const [status, setStatus] = useState("");
  const [differing, setDiffering] = useState(false);
  const [open, setOpen] = useState<string | null>(null);
  const rows = useShadow({ host, status, differing });
  const items = rows.data?.pages.flatMap((page) => page.items) ?? [];
  const rec = overview.shadow;
  const day = rec.last_24h;

  return (
    <>
      <Panel className={styles.strip} role="status" aria-label="The shadow recorder">
        <div
          className={styles.stripLine}
          data-tone={rec.last_error ? "red" : overview.shadow_enabled ? "sage" : undefined}
        >
          {overview.shadow_enabled ? (
            <Tag tone={rec.last_error ? "red" : "sage"} icon="timeline">
              Recording
            </Tag>
          ) : (
            <Tag tone="soft" icon="stop" outline>
              Recorder off
            </Tag>
          )}
          <span className={styles.stripText}>
            {overview.shadow_enabled ? (
              <>
                Every step is recorded next to its real decision
                {rec.last_sweep_at && <>, last {relative(rec.last_sweep_at)}</>}. Last 24 h:{" "}
                {day.total} recorded, {day.differing} where trial rules decide differently
                {day.degraded > 0 && `, ${day.degraded} with something missing`}.
              </>
            ) : (
              <>
                Nothing new is recorded, so replays only see what was recorded before. Turn it on
                with <span className={styles.mono}>[policy] shadow = true</span> in the hub’s
                configuration.
              </>
            )}
            {rec.last_error && <> The last sweep failed: {rec.last_error}</>}
          </span>
        </div>
      </Panel>

      <ShadowReplay overview={overview} names={names} />

      <section className={styles.section} aria-labelledby="recorded-title">
        <div className={styles.sectionBar}>
          <SectionHeading id="recorded-title" note="newest first">
            Recorded decisions
          </SectionHeading>
          <div className={styles.filters} role="search">
            <Select
              label="Host"
              value={host}
              onChange={setHost}
              options={[everyHost(""), ...hosts.map((h) => hostOption(h, h.id))]}
            />
            <Select
              label="Status"
              value={status}
              onChange={setStatus}
              options={[
                { value: "", label: "Any" },
                { value: "evaluated", label: "Judged" },
                { value: "unevaluable", label: "Inputs missing" },
                { value: "skipped", label: "Skipped" },
              ]}
            />
            <Checkbox checked={differing} onChange={setDiffering}>
              Only where trial rules differ
            </Checkbox>
          </div>
        </div>
        {rows.isError ? (
          <LoadError error={rows.error} onRetry={() => void rows.refetch()} />
        ) : !rows.data ? (
          <Loading label="Loading recorded decisions" delay={300} />
        ) : items.length === 0 ? (
          <Panel className={styles.card}>
            <EmptyState>
              {host || status || differing
                ? "Nothing recorded matches. Clear a filter to see more."
                : "Nothing recorded yet."}
            </EmptyState>
          </Panel>
        ) : (
          <Panel
            as="ul"
            className={`${styles.versions} ${rows.isPlaceholderData ? styles.dim : ""}`}
          >
            {items.map((row) => {
              const isOpen = open === row.execution_id;
              const st = recordLook(row.status);
              const enforced = row.enforced_outcome ? outcomeLook(row.enforced_outcome) : null;
              const trial = row.shadow_outcome ? outcomeLook(row.shadow_outcome) : null;
              const differs = enforced && trial && row.enforced_outcome !== row.shadow_outcome;
              return (
                <li key={row.execution_id} className={styles.version}>
                  <RowButton
                    className={styles.versionRow}
                    data-tone={
                      differs ? "ochre" : row.status === "evaluated" ? enforced?.tone : st.tone
                    }
                    aria-expanded={isOpen}
                    onClick={() => setOpen(isOpen ? null : row.execution_id)}
                  >
                    <span className={styles.what}>
                      <strong>
                        {names.contracts.get(row.contract) ?? row.contract} on{" "}
                        {names.hosts.get(row.host_id) ?? "a removed host"}
                      </strong>
                      <small>
                        <Time at={row.evaluated_at} exact /> ·{" "}
                        {row.policy_version
                          ? `under version ${row.policy_version}`
                          : "before any version was published"}
                        {row.reason && ` · ${recordReasonWord(row.reason)}`}
                      </small>
                    </span>
                    <span className={styles.tags}>
                      {row.status !== "evaluated" && (
                        <Tag tone={st.tone} icon={st.icon} outline>
                          {st.label}
                        </Tag>
                      )}
                      {enforced && (
                        <Tag tone={enforced.tone} icon={enforced.icon}>
                          {enforced.label}
                        </Tag>
                      )}
                      {differs && trial && (
                        <>
                          <span className={styles.meta}>trial:</span>
                          <Tag tone={trial.tone} icon={trial.icon} outline>
                            {trial.label}
                          </Tag>
                        </>
                      )}
                    </span>
                    <Icon
                      name="chevron"
                      className={`${styles.chevron} ${isOpen ? styles.turned : ""}`}
                    />
                  </RowButton>
                  <Collapse open={isOpen}>
                    <ShadowDetail executionId={row.execution_id} />
                  </Collapse>
                </li>
              );
            })}
          </Panel>
        )}
        {rows.hasNextPage && (
          <div className={styles.more}>
            <Button
              disabledReason={rows.isFetchingNextPage ? "Loading…" : undefined}
              onClick={() => void rows.fetchNextPage()}
            >
              Show older
            </Button>
          </div>
        )}
      </section>
    </>
  );
}
