/**
 * One install job: what was approved, and each host's progress. The hub does not push job
 * changes, so the page reads the job again every two seconds while a host is still at work.
 */
import { Link, useParams } from "react-router";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Icon } from "../../ui/icons";
import { Panel, SectionHeading, Tag } from "../../ui/kit";
import { PopOnChange } from "../../ui/PopOnChange";
import { StitchedTile, StitchProgress } from "../../ui/Stitch";
import { LoadError, Loading } from "../../ui/states";
import { Time } from "../incidents/Time";
import { packagePath } from "./PackageTable";
import { useJob, usePackagesStatus } from "./queries";
import { TargetCard } from "./TargetCard";
import { jobActive, jobLook, kindWord, latestTargets, targetDone } from "./tone";
import styles from "./Packages.module.css";

type Target = Schemas["InstallTargetDto"];

/** Attempts grouped by host, each group oldest first, hosts in the order they first appear. */
function byHost(targets: Target[]): Target[][] {
  const groups = new Map<string, Target[]>();
  for (const t of targets) groups.set(t.host_id, [...(groups.get(t.host_id) ?? []), t]);
  return [...groups.values()].map((g) => g.sort((a, b) => a.attempt - b.attempt));
}

/** The job page. */
export function JobPage() {
  const { id = "" } = useParams();
  const job = useJob(id);
  const status = usePackagesStatus();
  if (job.isPending) return <Loading label="Loading the job" />;
  if (job.isError) return <LoadError error={job.error} onRetry={() => void job.refetch()} />;
  const j = job.data;
  const look = jobLook(j);
  const latest = latestTargets(j);
  const done = latest.filter((t) => targetDone(t.status)).length;

  return (
    <div className={styles.detail}>
      <Panel as="section" className={styles.header} aria-labelledby="job-title">
        <Link to="/packages" className={styles.back}>
          <Icon name="back" />
          Packages
        </Link>
        <div className={styles.identity}>
          <StitchedTile tone={look.tone} label={look.label}>
            <Icon name="packages" size={20} />
          </StitchedTile>
          <div className={styles.identityText}>
            <h1 id="job-title" className={styles.title}>
              {kindWord(j.kind)} {j.name} <span className={styles.version}>{j.version}</span>
            </h1>
            <div className={styles.statusLine}>
              <PopOnChange value={look.label}>
                <Tag tone={look.tone} icon={look.icon}>
                  {look.label}
                </Tag>
              </PopOnChange>
              <span className={styles.soft}>
                {done} of {latest.length} {latest.length === 1 ? "host" : "hosts"} finished
              </span>
            </div>
          </div>
        </div>
        {/* The progress folds away when the last host finishes, so nothing below jumps. */}
        <div className={styles.progressFold}>
          <Collapse open={jobActive(j)}>
            <div className={styles.progressInner}>
              <StitchProgress
                done={done}
                total={latest.length}
                label={`${done} of ${latest.length} hosts finished`}
              />
            </div>
          </Collapse>
        </div>
        <dl className={styles.facts}>
          <div>
            <dt>Approved</dt>
            <dd>
              <Time at={j.created_at} /> by you
            </dd>
          </div>
          <div>
            <dt>Package</dt>
            <dd>
              <Link className={styles.inlineLink} to={packagePath(j)}>
                {j.name} {j.version}
              </Link>
            </dd>
          </div>
          <div>
            <dt>Plan</dt>
            <dd className={styles.mono}>{j.job_plan_hash.slice(0, 8)}</dd>
          </div>
        </dl>
      </Panel>

      <section aria-labelledby="targets-title" className={styles.section}>
        <SectionHeading
          id="targets-title"
          note={jobActive(j) ? "refreshes while a host is working" : undefined}
        >
          Hosts
        </SectionHeading>
        <Panel className={styles.card}>
          <ul className={styles.copies}>
            {byHost(j.targets).map((attempts) => (
              <TargetCard
                key={attempts[0]!.host_id}
                job={j}
                attempts={attempts}
                packagesOn={status.data?.enabled ?? false}
              />
            ))}
          </ul>
        </Panel>
      </section>
    </div>
  );
}
