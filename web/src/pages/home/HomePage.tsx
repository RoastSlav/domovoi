/** Home: whether the owner is needed, what is running, the hosts, and what happened since the last visit. */
import { Link } from "react-router";
import { DomovoiMark } from "../../ui/Domovoi";
import { LoadError, Loading } from "../../ui/states";
import { waitsOnOwner } from "../attention/data";
import { HOME_KINDS } from "../attention/tone";
import { useAttention } from "../attention/useAttention";
import { useNow } from "../attention/useNow";
import { AskBox } from "./AskBox";
import { HomeFooter } from "./HomeFooter";
import { HostsTable } from "./HostsTable";
import { NeedsYou } from "./NeedsYou";
import { SinceLastVisit } from "./SinceLastVisit";
import { StatusLine } from "./StatusLine";
import { WorkInProgress } from "./WorkInProgress";
import styles from "./HomePage.module.css";

function count(n: number, one: string, many: string) {
  return `${n} ${n === 1 ? one : many}`;
}

/** Shown before any host exists. */
function FirstRun() {
  return (
    <section className={styles.firstRun} aria-labelledby="first-run-title">
      <DomovoiMark size={52} />
      <h1 id="first-run-title">Add your first host</h1>
      <p>Domovoi watches nothing yet. Enroll an agent on a machine and it appears here.</p>
      <Link className={styles.link} to="/hosts">
        Go to Hosts →
      </Link>
    </section>
  );
}

/** The Home page. */
export function HomePage() {
  const attention = useAttention();
  const now = useNow();

  if (attention.isLoading) {
    return <Loading label="Looking around the house" />;
  }
  if (attention.error) {
    return <LoadError error={attention.error} onRetry={attention.retry} />;
  }

  const hosts = attention.hosts.data ?? [];
  if (hosts.length === 0) {
    return <FirstRun />;
  }
  const operations = attention.operations.data ?? [];
  // An incident that follows its cause counts with the cause.
  const incidents = (attention.incidents.data?.items ?? []).filter((i) => !i.follows);
  const needs = attention.items.filter((item) => HOME_KINDS.has(item.kind));
  const work = operations.filter((operation) => !waitsOnOwner(operation));

  const others: string[] = [];
  if (work.length > 0) others.push(count(work.length, "operation running", "operations running"));
  const paused = attention.items.filter((item) => item.kind === "paused").length;
  if (paused > 0) others.push(count(paused, "operation paused", "operations paused"));
  const warnings = attention.items.filter((item) => item.kind === "warning").length;
  if (warnings > 0) others.push(count(warnings, "incident open", "incidents open"));
  const advisories = attention.items.filter((item) => item.kind === "advisory").length;
  if (advisories > 0) others.push(count(advisories, "advisory", "advisories"));

  return (
    <div className={styles.page}>
      <div className={styles.grid}>
        <div className={styles.left}>
          <StatusLine
            needs={needs.length}
            elsewhere={attention.items.length - needs.length}
            others={others}
            updatedAt={attention.updatedAt}
            now={now}
          />
          <AskBox />
          <NeedsYou items={needs} now={now} />
          <WorkInProgress operations={work} hosts={hosts} now={now} />
          <HostsTable hosts={hosts} operations={operations} incidents={incidents} now={now} />
        </div>
        <SinceLastVisit className={styles.right} hosts={hosts} needs={needs.length} now={now} />
      </div>
      <HomeFooter hosts={hosts} />
    </div>
  );
}
