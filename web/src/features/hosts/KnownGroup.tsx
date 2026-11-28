import { Link } from "react-router";
import {
  useAcceptKnown,
  type FirstScanKnown,
  type FirstScanReview,
} from "../../api/hooks/firstScan";
import {
  Button,
  Card,
  Cluster,
  EmptyState,
  ErrorDetail,
  InlineMessage,
  Section,
  Stack,
  Tag,
  useActionFeedback,
} from "../../components";

/** What a known condition is, in words a person reads in a list. */
function describe(entry: FirstScanKnown): string {
  const what = entry.check === "container.new" ? "Container" : "Listener";
  return `${what} ${entry.target ?? "(any)"}`;
}

/**
 * The listeners and containers the hub accepted as known conditions when the host joined.
 * They stay listed, so nothing is accepted out of sight; "Mark all as expected" is allowed here
 * and only here, because each one is a fact about the machine rather than a fault.
 */
export function KnownGroup({ host, review }: { host: string; review: FirstScanReview }) {
  const accept = useActionFeedback(useAcceptKnown(host), {
    success: (data) => `Marked ${data.accepted} known conditions as expected`,
    error: "mark the known conditions as expected",
    errorDisplay: "inline",
  });
  const rebaselined = review.known.some((entry) => entry.rebaselined);
  return (
    <Section
      title="Accepted as known"
      description="Listeners and containers that were already there. They are known conditions, listed here so you can check them."
      actions={
        review.known_unreviewed > 0 && (
          <Button
            loading={accept.isPending}
            hint="Marks every unreviewed listener and container as expected. Findings that need a decision are not touched."
            onClick={() => accept.mutate()}
          >
            Mark all as expected
          </Button>
        )
      }
    >
      <Stack gap={2}>
        {rebaselined && (
          <InlineMessage tone="warning" title="This host started over">
            Its agent lost its saved state and listed what it found again. New entries below were
            added that way.
          </InlineMessage>
        )}
        {accept.error && (
          <InlineMessage tone="danger" title={accept.error.title}>
            <ErrorDetail error={accept.error} />
          </InlineMessage>
        )}
        {review.known.length === 0 ? (
          <EmptyState icon="shield" title="Nothing accepted as known">
            <p>No listener or container was accepted when this host joined.</p>
          </EmptyState>
        ) : (
          review.known.map((entry) => (
            <Card key={entry.rule_id}>
              <Cluster gap={2}>
                <span>{describe(entry)}</span>
                <Tag {...(entry.reviewed ? {} : { tone: "warning" as const })}>
                  {entry.reviewed ? "Reviewed" : "Not reviewed"}
                </Tag>
                {entry.rebaselined && <Tag>Added after the agent started over</Tag>}
                <Link to="/rules">Known conditions</Link>
              </Cluster>
            </Card>
          ))
        )}
      </Stack>
    </Section>
  );
}
