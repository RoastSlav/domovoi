/** One incident: the narrative on the left, the facts and similar fixes on the right. */
import { useParams } from "react-router";
import { LoadError, Loading } from "../../ui/states";
import { AskSection } from "./AskSection";
import { CardSection } from "./CardSection";
import { EvidenceSection } from "./EvidenceSection";
import { Facts, SimilarFixes } from "./FactsPanel";
import { FirstScanDecision } from "./FirstScanDecision";
import { IncidentHeader } from "./IncidentHeader";
import { IncidentTimeline } from "./IncidentTimeline";
import { useIncident } from "./queries";
import { WorkSection } from "./WorkSection";
import styles from "./IncidentPage.module.css";

/** Shows an incident and the commands that are legal for it now. */
export function IncidentPage() {
  const { id = "" } = useParams();
  const query = useIncident(id);

  if (query.isPending) {
    return <Loading label="Loading the incident" />;
  }
  if (query.isError) {
    return <LoadError error={query.error} onRetry={() => void query.refetch()} />;
  }

  const detail = query.data;
  const { incident } = detail;
  const firstScanWaiting =
    incident.first_scan &&
    incident.status !== "resolved" &&
    !detail.timeline.some((entry) => entry.kind === "first_scan.decided");

  return (
    <article className={styles.page} aria-labelledby="incident-title">
      <div className={styles.main}>
        <IncidentHeader detail={detail} />
        {firstScanWaiting && <FirstScanDecision incident={incident} />}
        <CardSection detail={detail} />
        <EvidenceSection detail={detail} />
        <WorkSection detail={detail} />
        <AskSection id={incident.id} />
        <IncidentTimeline entries={detail.timeline} />
      </div>
      <aside className={styles.side} aria-label="Facts and similar fixes">
        <Facts detail={detail} />
        <SimilarFixes id={incident.id} />
      </aside>
    </article>
  );
}
