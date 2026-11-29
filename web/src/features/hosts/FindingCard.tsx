import { useState } from "react";
import { Link } from "react-router";
import { useDecideFinding, type FirstScanFinding } from "../../api/hooks/firstScan";
import {
  Button,
  Card,
  Cluster,
  ErrorDetail,
  InlineMessage,
  Stack,
  StatusPill,
  Tag,
  useActionFeedback,
} from "../../components";
import { severityMeta } from "../../design/tone";
import { ExpectedFindingDialog } from "./ExpectedFindingDialog";

/** What a person already decided about a finding, in words. */
function decidedText(finding: FirstScanFinding): string {
  return finding.decision === "expected"
    ? `Marked expected: ${finding.note ?? "no note"}`
    : "Kept as a problem";
}

/**
 * One finding of the first scan: what it is, its severity, and the two answers a person can
 * give. A decided finding says what was decided and stays listed.
 */
export function FindingCard({ host, finding }: { host: string; finding: FirstScanFinding }) {
  const [asking, setAsking] = useState(false);
  const incident = finding.incident;
  const decide = useActionFeedback(useDecideFinding(host), {
    success: "Kept as a problem: it stays an open incident",
    error: "keep the finding as a problem",
    errorDisplay: "inline",
  });
  return (
    <Card tone={severityMeta(incident.severity).tone}>
      <Stack gap={2}>
        <Cluster gap={2}>
          <StatusPill meta={severityMeta(incident.severity)} size="sm" />
          <Link to={`/incidents/${incident.id}`}>{incident.title}</Link>
          {!finding.waiting && <Tag>{decidedText(finding)}</Tag>}
        </Cluster>
        {finding.waiting && (
          <Cluster gap={2}>
            <Button
              loading={decide.isPending}
              hint="Keeps the incident open, with its alerts and triage, and takes it off this list."
              onClick={() => decide.mutate({ id: incident.id, body: { decision: "problem" } })}
            >
              It is a problem
            </Button>
            <Button
              hint="Makes a known condition with your note, and closes the incident."
              onClick={() => setAsking(true)}
            >
              It is expected
            </Button>
          </Cluster>
        )}
        {decide.error && (
          <InlineMessage tone="danger" title={decide.error.title}>
            <ErrorDetail error={decide.error} />
          </InlineMessage>
        )}
      </Stack>
      {asking && (
        <ExpectedFindingDialog host={host} incident={incident} onClose={() => setAsking(false)} />
      )}
    </Card>
  );
}
