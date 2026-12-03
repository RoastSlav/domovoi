/**
 * The packages installed on a host, on its Skills tab: the same rows and skills switch as the
 * Packages page, so a package's skills can be switched where the host's other skills are.
 */
import { Panel, SectionHeading } from "../../ui/kit";
import { LoadError } from "../../ui/states";
import { CopyRow } from "./HostCopies";
import { useHostPackages, usePackagesStatus } from "./queries";
import styles from "./Packages.module.css";

/** The section; nothing at all when the host has no packages. */
export function HostPackageSkills({ host, connected }: { host: string; connected: boolean }) {
  const copies = useHostPackages(host);
  const status = usePackagesStatus();
  if (copies.isError) {
    return <LoadError error={copies.error} onRetry={() => void copies.refetch()} />;
  }
  if (!copies.data || copies.data.entries.length === 0) return null;
  return (
    <section aria-labelledby="host-packages-title" className={styles.section}>
      <SectionHeading id="host-packages-title" note="installing never switches skills on">
        Package skills
      </SectionHeading>
      <Panel className={styles.card}>
        <ul className={styles.copies}>
          {copies.data.entries.map((c) => (
            <CopyRow
              key={`${c.name}@${c.version}`}
              host={host}
              copy={c}
              packagesOn={status.data?.enabled ?? false}
              connected={connected}
              title="package"
            />
          ))}
        </ul>
      </Panel>
    </section>
  );
}
