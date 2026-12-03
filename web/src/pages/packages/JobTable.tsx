/** Install jobs as rows: state, what and where, how far it got, and when it was approved. */
import { PopOnChange } from "../../ui/PopOnChange";
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { HostName, Panel, Tag } from "../../ui/kit";
import { StitchProgress } from "../../ui/Stitch";
import { Time } from "../incidents/Time";
import { jobActive, jobLook, kindWord, latestTargets, packageLabel, targetDone } from "./tone";
import list from "../../ui/listPage.module.css";
import styles from "./Packages.module.css";

type Job = Schemas["InstallJobDto"];

/** "2 of 3 hosts done", or the hosts that need a look once it has finished. */
function progressLine(job: Job): string {
  const latest = latestTargets(job);
  const done = latest.filter((t) => targetDone(t.status)).length;
  if (jobActive(job))
    return `${done} of ${latest.length} ${latest.length === 1 ? "host" : "hosts"} done`;
  const bad = latest.filter((t) => t.status !== "succeeded" && t.status !== "cancelled").length;
  return bad === 0 ? "" : `${bad} ${bad === 1 ? "host needs" : "hosts need"} a look`;
}

function JobRow({ job }: { job: Job }) {
  const look = jobLook(job);
  const latest = latestTargets(job);
  const done = latest.filter((t) => targetDone(t.status)).length;
  const line = progressLine(job);
  return (
    <tr className={list.row} data-tone={look.tone}>
      <td className={list.statusCol}>
        <PopOnChange value={look.label}>
          <Tag tone={look.tone} icon={look.icon}>
            {look.label}
          </Tag>
        </PopOnChange>
        {line && <span className={list.waitLine}>{line}</span>}
        {jobActive(job) && (
          <span className={styles.jobProgress}>
            <StitchProgress done={done} total={latest.length} label={line} />
          </span>
        )}
      </td>
      <td className={list.what}>
        <Link to={`/packages/jobs/${job.id}`} className={list.title}>
          {kindWord(job.kind)} {packageLabel(job)}
        </Link>
        <span className={list.where}>
          {latest.map((t) => (
            <HostName key={t.host_id}>{t.host_name}</HostName>
          ))}
        </span>
      </td>
      <td className={list.seen}>
        <Time at={job.created_at} />
      </td>
    </tr>
  );
}

/** Jobs in a panel table. */
export function JobTable({ jobs, label }: { jobs: Job[]; label: string }) {
  return (
    <Panel className={list.tableWrap}>
      <table className={list.table} aria-label={label}>
        <thead>
          <tr>
            <th scope="col">Status</th>
            <th scope="col">Job</th>
            <th scope="col">Approved</th>
          </tr>
        </thead>
        <tbody className="stagger">
          {jobs.map((job) => (
            <JobRow key={job.id} job={job} />
          ))}
        </tbody>
      </table>
    </Panel>
  );
}
