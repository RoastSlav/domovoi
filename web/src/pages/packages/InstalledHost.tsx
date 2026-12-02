/**
 * One host's installed packages on the Packages page: a header that says once what is true of
 * the whole host (online, whether its agent runs as root, how many skills run), then one compact
 * line per package, the ones that need a look first, each with its skills switch.
 */
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Button, Tag } from "../../ui/kit";
import { PopOnChange } from "../../ui/PopOnChange";
import { Result } from "../incidents/Result";
import { linkLook } from "../hosts/tone";
import { packagePath } from "./PackageTable";
import { usePackageCommands } from "./queries";
import { SkillsSwitch } from "./SkillsSwitch";
import { copyLook, keyLook, skillsLook } from "./tone";
import styles from "./Packages.module.css";

type Host = Schemas["HostDto"];
type Copy = Schemas["HostPackageDto"];

/** Whether a copy needs a look: its files, its signer, or how its agent treats the key. */
export function needsLook(copy: Copy): boolean {
  return copy.status !== "active" || copy.key_state !== "trusted";
}

/** One package on the host, in a single line where there is room. */
function CopyLine({ host, copy, packagesOn }: { host: Host; copy: Copy; packagesOn: boolean }) {
  const state = copyLook(copy.status);
  const skills = skillsLook(copy);
  const key = keyLook(copy.key_state);
  const tone =
    copy.status !== "active" ? state.tone : copy.key_state !== "trusted" ? key.tone : skills.tone;
  return (
    <li className={styles.line} data-tone={tone}>
      <Link className={styles.lineName} to={packagePath(copy)}>
        {copy.name} <span className={styles.soft}>{copy.version}</span>
      </Link>
      <span className={styles.tags}>
        {copy.status !== "active" && (
          <PopOnChange value={state.label}>
            <Tag tone={state.tone} icon={state.icon}>
              {state.label}
            </Tag>
          </PopOnChange>
        )}
        {copy.key_state !== "trusted" && copy.status === "active" && (
          <Tag tone={key.tone} icon={key.icon} outline>
            {key.label}
          </Tag>
        )}
        <PopOnChange value={skills.label}>
          <Tag tone={skills.tone} icon={skills.icon} outline>
            {skills.label}
          </Tag>
        </PopOnChange>
      </span>
      <span className={styles.lineSkills}>{copy.skills.join(", ")}</span>
      <SkillsSwitch
        host={host.name}
        copy={copy}
        packagesOn={packagesOn}
        connected={host.connected}
      />
    </li>
  );
}

/** The host's header and its packages. */
export function InstalledHost({
  host,
  copies,
  packagesOn,
}: {
  host: Host;
  copies: Copy[];
  packagesOn: boolean;
}) {
  const { refresh } = usePackageCommands();
  const link = linkLook(host);
  const running = copies.filter((c) => c.skills_enabled).length;
  const look = copies.filter(needsLook).length;
  const root = copies.some((c) => c.privilege_boundary === "not_in_effect");
  const sorted = [...copies].sort(
    (a, b) => Number(needsLook(b)) - Number(needsLook(a)) || a.name.localeCompare(b.name),
  );
  const count = [
    `${copies.length} ${copies.length === 1 ? "package" : "packages"}`,
    running > 0 ? `skills on in ${running}` : "no skills on",
    look > 0 ? `${look} ${look === 1 ? "needs" : "need"} a look` : null,
  ]
    .filter(Boolean)
    .join(" · ");
  return (
    <section className={styles.hostGroup} aria-label={`Installed on ${host.name}`}>
      <header className={styles.hostHead}>
        <Link className={styles.hostName} to={`/hosts/${host.name}`}>
          <Icon name="hosts" />
          {host.name}
        </Link>
        <Tag tone={link.tone} icon={link.icon}>
          {link.label}
        </Tag>
        <span className={styles.soft}>{count}</span>
        <Button
          icon="refresh"
          onClick={() => refresh.mutate(host.name)}
          disabledReason={
            !packagesOn
              ? "Packages are switched off on this hub (Settings)."
              : !host.connected
                ? "The host is offline."
                : refresh.isPending
                  ? "Asking the host…"
                  : undefined
          }
        >
          Check
        </Button>
      </header>
      {root && (
        <p className={styles.caution}>
          <Icon name="alert" size={14} />
          The agent runs as root on {host.name}: no separate account protects the host from these
          packages' skills.
        </p>
      )}
      <Result of={refresh} success={`${host.name} listed what it has installed.`} />
      <ul className={styles.lines}>
        {sorted.map((c) => (
          <CopyLine key={`${c.name}@${c.version}`} host={host} copy={c} packagesOn={packagesOn} />
        ))}
      </ul>
    </section>
  );
}
