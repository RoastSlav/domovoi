/**
 * One installed copy of a package on a host, as the hub last saw it: its state, whether its
 * skills run, how the agent treats its signer, and the switch for its skills.
 */
import { PopOnChange } from "../../ui/PopOnChange";
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Tag } from "../../ui/kit";
import { Time } from "../incidents/Time";
import { sentenceCase } from "../operations/tone";
import { packagePath } from "./PackageTable";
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
  /**
   * What the row leads with: the package (on one host's list), the host (on a package's page),
   * or both (on the list across hosts).
   */
  title: "package" | "host" | "both";
}) {
  const state = copyLook(copy.status);
  const skills = skillsLook(copy);
  const key = keyLook(copy.key_state);
  return (
    <li className={styles.copy} data-tone={state.tone === "sage" ? skills.tone : state.tone}>
      <div className={styles.copyText}>
        {title === "both" ? (
          <span className={styles.copyTitle}>
            <Link to={packagePath(copy)}>
              {copy.name} <span className={styles.soft}>{copy.version}</span>
            </Link>
            <span className={styles.on}> on </span>
            <Link to={`/hosts/${host}`}>{host}</Link>
          </span>
        ) : title === "package" ? (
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
