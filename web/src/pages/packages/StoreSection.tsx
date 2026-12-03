/**
 * The imported packages: the store's room, then the newest few with the rest one press away,
 * so a long store does not push everything else down. A name in the filter shows every match.
 */
import { useState } from "react";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Button, Panel, SectionHeading } from "../../ui/kit";
import { EmptyPanel, EmptyState, LoadError, Loading } from "../../ui/states";
import { matches, type Placed } from "./Installed";
import { PackageTable } from "./PackageTable";
import { usePackages } from "./queries";
import { StoreLine } from "./StoreLine";
import styles from "./Packages.module.css";

/** How many packages show before "Show all". */
const FIRST = 8;

/** The store section. */
export function StoreSection({
  status,
  placed,
  query,
  canImport,
  onImport,
}: {
  status: Schemas["PackagesStatusDto"] | undefined;
  placed: Placed[];
  query: string;
  canImport: boolean;
  onImport: () => void;
}) {
  const packages = usePackages();
  const [all, setAll] = useState(false);
  const found = (packages.data ?? [])
    .filter((p) => matches(p.name, query))
    .sort((a, b) => b.imported_at.localeCompare(a.imported_at));
  const filtered = query.trim() !== "";
  const shown = all || filtered ? found : found.slice(0, FIRST);

  return (
    <section aria-labelledby="store-title" className={styles.section}>
      <SectionHeading id="store-title" note="the hub checked each signature">
        Imported packages
      </SectionHeading>
      {status && <StoreLine status={status} />}
      {packages.isPending ? (
        <Loading label="Loading packages" />
      ) : packages.isError ? (
        <LoadError error={packages.error} onRetry={() => void packages.refetch()} />
      ) : packages.data.length === 0 ? (
        <Panel>
          <EmptyPanel
            title="No packages yet"
            action={
              canImport ? (
                <Button icon="download" onClick={onImport}>
                  Import the first one
                </Button>
              ) : undefined
            }
          >
            A package is a signed archive of skills. Import it here, then install it on hosts.
          </EmptyPanel>
        </Panel>
      ) : found.length === 0 ? (
        <Panel className={styles.card}>
          <EmptyState>No imported package matches “{query.trim()}”.</EmptyState>
        </Panel>
      ) : (
        // The list glides when it grows to show all.
        <Collapse open>
          <PackageTable items={shown} placed={placed} />
          {!filtered && found.length > FIRST && (
            <div className={styles.more}>
              <Button onClick={() => setAll(!all)} aria-expanded={all}>
                {all ? `Show the newest ${FIRST}` : `Show all ${found.length} packages`}
              </Button>
            </div>
          )}
        </Collapse>
      )}
    </section>
  );
}
