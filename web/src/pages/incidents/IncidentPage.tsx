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
import { LinksSection } from "./LinksSection";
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
        <LinksSection
          id={incident.id}
          links={detail.links}
          resolved={incident.status === "resolved"}
        />
        <CardSection detail={detail} />
        <EvidenceSection detail={detail} />
        <WorkSection detail={detail} />
        <SimilarFixes id={incident.id} />
        {/* The chat comes last, so the page reads top to bottom and ends where you ask. */}
        <AskSection id={incident.id} />
      </div>
      <aside className={styles.side} aria-label="Facts and timeline">
        <Facts detail={detail} />
        <IncidentTimeline entries={detail.timeline} />
      </aside>
    </article>
  );
}
