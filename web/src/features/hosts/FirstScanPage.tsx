import { Link, useParams } from "react-router";
import { useFirstScan, type FirstScanReview } from "../../api/hooks/firstScan";
import {
  EmptyState,
  PageHeader,
  QueryBoundary,
  Section,
  Skeleton,
  Stack,
  Visible,
} from "../../components";
import { FindingCard } from "./FindingCard";
import { KnownGroup } from "./KnownGroup";

/** The two kinds of finding a person decides about, and what each means. */
const GROUPS: Record<string, { description: string; title: string }> = {
  real: {
    title: "Problems found right now",
    description:
      "Things that are wrong at this moment: a failed service, a full disk. Decide about each one.",
  },
  history: {
    title: "Things that already happened",
    description:
      "Logins, restarts and similar events from before the agent started. They are history, not a fault you can fix.",
  },
};

function Groups({ host, review }: { host: string; review: FirstScanReview }) {
  if (review.groups.length === 0) {
    return (
      <EmptyState icon="shield" title="No findings from the first scan">
        <p>Nothing needs a decision. Anything that goes wrong from now on is a normal incident.</p>
      </EmptyState>
    );
  }
  return (
    <>
      {review.groups.map((group) => (
        <Section
          key={group.class}
          title={GROUPS[group.class]?.title ?? group.class}
          description={GROUPS[group.class]?.description}
        >
          <Stack gap={2}>
            {group.findings.map((finding) => (
              <FindingCard key={finding.incident.id} host={host} finding={finding} />
            ))}
          </Stack>
        </Section>
      ))}
    </>
  );
}

/**
 * What a new host's first scan found, for a person to go through one by one: real problems
 * first, then history, then the listeners and containers the hub accepted as known. Nothing is
 * muted or closed until somebody decides.
 */
export function FirstScanPage() {
  const { name = "" } = useParams();
  const review = useFirstScan(name);
  return (
    <QueryBoundary
      query={review}
      context="load the first-scan review"
      loading={<Skeleton shape="rows" count={4} />}
    >
      {(data) => (
        <Stack gap={5}>
          <PageHeader
            title={`What we found on ${data.host}`}
            intro={
              <>
                The first scan of a new host finds what was already true. Decide about each finding:
                keep it as a problem, or say it is expected.{" "}
                <Link to={`/hosts/${data.host}`}>Back to the host</Link>
              </>
            }
          />
          <Visible category="P0" id="firstscan.waiting">
            <p role="status">
              {data.waiting === 0
                ? "Nothing is waiting for your decision."
                : `${data.waiting} finding${data.waiting === 1 ? "" : "s"} waiting for your decision.`}
            </p>
          </Visible>
          <Visible category="P0" id="firstscan.findings">
            <Stack gap={5}>
              <Groups host={data.host} review={data} />
            </Stack>
          </Visible>
          <Visible category="P1" id="firstscan.known">
            <KnownGroup host={data.host} review={data} />
          </Visible>
        </Stack>
      )}
    </QueryBoundary>
  );
}
