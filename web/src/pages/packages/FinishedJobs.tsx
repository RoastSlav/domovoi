/** Finished install jobs: the newest few, the rest of the latest 20 one press away. */
import { useState } from "react";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Button, Panel, SectionHeading } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { matches } from "./Installed";
import { JobTable } from "./JobTable";
import styles from "./Packages.module.css";

/** How many jobs show before "Show all". */
const FIRST = 5;

/** The finished jobs section. */
export function FinishedJobs({
  jobs,
  pending,
  error,
  onRetry,
  hostName,
  query,
}: {
  jobs: Schemas["InstallJobDto"][];
  pending: boolean;
  error: unknown;
  onRetry: () => void;
  hostName: string | null;
  query: string;
}) {
  const [all, setAll] = useState(false);
  const found = jobs.filter((j) => matches(j.name, query));
  const filtered = query.trim() !== "";
  const shown = all || filtered ? found : found.slice(0, FIRST);
  return (
    <section aria-labelledby="finished-title" className={styles.section}>
      <SectionHeading id="finished-title" note="the latest 20">
        Finished jobs
      </SectionHeading>
      {pending ? (
        <Loading label="Loading jobs" delay={300} />
      ) : error ? (
        <LoadError error={error} onRetry={onRetry} />
      ) : found.length === 0 ? (
        <Panel className={styles.card}>
          <EmptyState>
            {filtered
              ? `No finished job matches “${query.trim()}”.`
              : hostName
                ? `No finished jobs on ${hostName}.`
                : "No install has finished yet."}
          </EmptyState>
        </Panel>
      ) : (
        <Collapse open>
          <JobTable jobs={shown} label="Finished jobs" />
          {!filtered && found.length > FIRST && (
            <div className={styles.more}>
              <Button onClick={() => setAll(!all)} aria-expanded={all}>
                {all ? `Show the newest ${FIRST}` : `Show all ${found.length} jobs`}
              </Button>
            </div>
          )}
        </Collapse>
      )}
    </section>
  );
}
