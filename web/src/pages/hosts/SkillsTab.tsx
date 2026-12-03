/**
 * What a host can do: its skills (each switch only narrows), every capability with why it is or
 * is not available, and what the host lets run without a person, which only the host can change.
 */
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Checkbox } from "../../ui/fields";
import { Icon } from "../../ui/icons";
import { Panel, SectionHeading, Tag } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { Result } from "../incidents/Result";
import { riskLook } from "../operations/tone";
import { HostPackageSkills } from "../packages/HostPackageSkills";
import { CapabilityGroups } from "./CapabilityGroups";
import { useCapabilities, useCeiling, useHostCommands, useSkills } from "./queries";
import styles from "./HostPage.module.css";

function Skills({ name }: { name: string }) {
  const skills = useSkills(name);
  const { setSkill } = useHostCommands(name);
  return (
    <section aria-labelledby="skills-title">
      <SectionHeading id="skills-title" note="a switch only narrows; running still needs approval">
        Skills
      </SectionHeading>
      <Panel className={styles.card}>
        {skills.isPending ? (
          <Loading label="Reading the skills" delay={300} />
        ) : skills.isError ? (
          <LoadError error={skills.error} onRetry={() => void skills.refetch()} />
        ) : skills.data.length === 0 ? (
          <EmptyState>The agent reports no skills.</EmptyState>
        ) : (
          <SkillList
            name={name}
            skills={skills.data}
            onSet={(skill, enabled) => setSkill.mutate({ skill, enabled })}
          />
        )}
        <Result of={setSkill} success="Saved." />
      </Panel>
    </section>
  );
}

/** The skills, with a reason most of them share said once above them. */
function SkillList({
  skills,
  onSet,
}: {
  name: string;
  skills: Schemas["SkillDto"][];
  onSet: (skill: string, enabled: boolean) => void;
}) {
  const reasons = skills.filter((s) => !s.available).map((s) => s.unavailable_reason ?? "");
  const common = reasons.length > 1 && reasons.every((r) => r === reasons[0]) ? reasons[0] : null;
  return (
    <>
      {common && (
        <p className={styles.notice}>
          <Icon name="info" />
          <span>
            {reasons.length === skills.length
              ? "None of these can run now: "
              : `${reasons.length} cannot run now: `}
            {common}.
          </span>
        </p>
      )}
      <ul className={styles.list}>
        {skills.map((s) => {
          const risk = riskLook(s.risk === "unknown" ? null : s.risk);
          return (
            <li key={s.name} className={styles.skill}>
              <Checkbox
                checked={s.enabled}
                onChange={(enabled) => onSet(s.name, enabled)}
                disabled={Boolean(common) && !s.available && !s.enabled}
                disabledReason={
                  !common && !s.available && !s.enabled
                    ? (s.unavailable_reason ?? "Cannot run here.")
                    : undefined
                }
                description={s.description}
              >
                <code>{s.name}</code>
              </Checkbox>
              <span className={styles.meta}>
                <Tag tone={risk.tone} icon={risk.icon}>
                  {s.risk === "unknown" ? "Risk not known" : risk.label}
                </Tag>
                {s.applies_to.length > 0 && (
                  <span className={styles.soft}>for {s.applies_to.join(", ")}</span>
                )}
                {s.package && <span className={styles.soft}>from package {s.package}</span>}
              </span>
            </li>
          );
        })}
      </ul>
    </>
  );
}

function Capabilities({ name }: { name: string }) {
  const caps = useCapabilities(name);
  if (caps.isPending) return <Loading label="Reading what it can do" delay={300} />;
  if (caps.isError) return <LoadError error={caps.error} onRetry={() => void caps.refetch()} />;
  return (
    <section aria-labelledby="caps-title">
      <SectionHeading id="caps-title" note="available never means approved">
        What it can do
      </SectionHeading>
      <Panel className={styles.card}>
        <CapabilityGroups entries={caps.data.entries} />
      </Panel>
    </section>
  );
}

function Ceiling({ name }: { name: string }) {
  const ceiling = useCeiling(name);
  if (ceiling.isPending) return <Loading label="Reading the unattended limits" delay={300} />;
  if (ceiling.isError)
    return <LoadError error={ceiling.error} onRetry={() => void ceiling.refetch()} />;
  const c = ceiling.data;
  return (
    <section aria-labelledby="ceiling-title">
      <SectionHeading id="ceiling-title" note="set on the host in agent.toml [unattended]">
        What may run without you
      </SectionHeading>
      <Panel className={styles.card}>
        {c.reporting === "unreadable" ? (
          <p>The host's limits could not be read: {c.unreadable_reason}</p>
        ) : c.entries.length === 0 ? (
          <EmptyState>
            Nothing. Every action on this host waits for a person, and no policy can change that.
          </EmptyState>
        ) : (
          <ul className={styles.list}>
            {c.entries.map((e) => (
              <li key={e.contract}>
                <span className={styles.meta}>
                  <code>{e.contract}</code>
                  <span className={styles.soft}>at most {e.max_per_hour} an hour</span>
                </span>
              </li>
            ))}
          </ul>
        )}
      </Panel>
    </section>
  );
}

/** The Skills tab. */
export function SkillsTab({ name, connected }: { name: string; connected: boolean }) {
  return (
    <div className={styles.tabBody}>
      <Skills name={name} />
      <HostPackageSkills host={name} connected={connected} />
      <Capabilities name={name} />
      <Ceiling name={name} />
      <p className={styles.soft}>
        Install jobs and checking what is installed are on{" "}
        <Link className={styles.inlineLink} to={`/packages?host=${name}`}>
          Packages
        </Link>
        .
      </p>
    </div>
  );
}
