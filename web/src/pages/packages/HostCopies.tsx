/**
 * What one host has installed, as the hub last saw it: each copy's state, whether its skills
 * run, how the agent treats its signer, and the switch for its skills. Refresh asks the agent
 * to list what is really there (the step to take after an outcome nobody knows).
 */
import { PopOnChange } from "../../ui/PopOnChange";
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Button, Panel, SectionHeading, Tag } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { Result } from "../incidents/Result";
import { Time } from "../incidents/Time";
import { sentenceCase } from "../operations/tone";
import { packagePath } from "./PackageTable";
import { usePackageCommands, useHostPackages } from "./queries";
import { SkillsSwitch } from "./SkillsSwitch";
import { copyLook, keyLook, skillsLook } from "./tone";
import styles from "./Packages.module.css";

type Copy = Schemas["HostPackageDto"];

/** One installed copy as a row: what it is, its states, and its switch at the right. */
export function CopyRow({
  host,
  copy,
  packagesOn,
  connected,
  title,
}: {
  host: string;
  copy: Copy;
  packagesOn: boolean;
  connected: boolean;
  /** What the row leads with: the package (on a host's list) or the host (on a package's page). */
  title: "package" | "host";
}) {
  const state = copyLook(copy.status);
  const skills = skillsLook(copy);
  const key = keyLook(copy.key_state);
  return (
    <li className={styles.copy} data-tone={state.tone === "sage" ? skills.tone : state.tone}>
      <div className={styles.copyText}>
        {title === "package" ? (
          <Link className={styles.copyTitle} to={packagePath(copy)}>
            {copy.name} <span className={styles.soft}>{copy.version}</span>
          </Link>
        ) : (
          <Link className={styles.copyTitle} to={`/hosts/${host}`}>
            {host} <span className={styles.soft}>{copy.version}</span>
          </Link>
        )}
        <span className={styles.tags}>
          <PopOnChange value={state.label}>
            <Tag tone={state.tone} icon={state.icon}>
              {state.label}
            </Tag>
          </PopOnChange>
          <PopOnChange value={skills.label}>
            <Tag tone={skills.tone} icon={skills.icon} outline>
              {skills.label}
            </Tag>
          </PopOnChange>
          {copy.key_state !== "trusted" && (
            <Tag tone={key.tone} icon={key.icon} outline>
              {key.label}
            </Tag>
          )}
        </span>
        {/* The hub's reason only adds something when the signer or the files are the cause;
            otherwise "Skills off" already says it. */}
        {copy.skills_off_reason && !copy.skills_enabled && copy.status !== "active" && (
          <span className={styles.soft}>{sentenceCase(copy.skills_off_reason)}</span>
        )}
        {copy.privilege_boundary === "not_in_effect" && (
          <span className={styles.caution}>
            <Icon name="alert" size={14} />
            The agent runs as root here: no separate account protects the host from this package's
            skills.
          </span>
        )}
        <span className={styles.soft}>
          Installed <Time at={copy.installed_at} />
          {copy.skills.length > 0 && <> · skills {copy.skills.join(", ")}</>}
        </span>
      </div>
      <SkillsSwitch host={host} copy={copy} packagesOn={packagesOn} connected={connected} />
    </li>
  );
}

/** The host's section on the Packages page. */
export function HostCopies({
  host,
  packagesOn,
  connected,
}: {
  host: string;
  packagesOn: boolean;
  connected: boolean;
}) {
  const copies = useHostPackages(host);
  const { refresh } = usePackageCommands();
  const refreshBlocked = !packagesOn
    ? "Packages are switched off on this hub (Settings)."
    : !connected
      ? "The host is offline."
      : refresh.isPending
        ? "Asking the host…"
        : undefined;
  return (
    <section aria-labelledby="copies-title" className={styles.section}>
      <SectionHeading
        id="copies-title"
        note={
          copies.data?.observed_at ? (
            <>
              checked <Time at={copies.data.observed_at} />
            </>
          ) : (
            "as the hub last saw it"
          )
        }
      >
        Installed on {host}
      </SectionHeading>
      <Panel className={styles.card}>
        <div className={styles.cardBar}>
          <Link className={styles.inlineLink} to={`/hosts/${host}`}>
            <Icon name="hosts" /> {host}
          </Link>
          <Button
            icon="refresh"
            onClick={() => refresh.mutate(host)}
            disabledReason={refreshBlocked}
          >
            Check the host
          </Button>
        </div>
        <Result of={refresh} success="The host listed what it has installed." />
        {copies.isPending ? (
          <Loading label="Reading what is installed" delay={300} />
        ) : copies.isError ? (
          <LoadError error={copies.error} onRetry={() => void copies.refetch()} />
        ) : copies.data.entries.length === 0 ? (
          <EmptyState>No packages are installed on {host}.</EmptyState>
        ) : (
          <ul className={styles.copies}>
            {copies.data.entries.map((c) => (
              <CopyRow
                key={`${c.name}@${c.version}`}
                host={host}
                copy={c}
                packagesOn={packagesOn}
                connected={connected}
                title="package"
              />
            ))}
          </ul>
        )}
      </Panel>
    </section>
  );
}
