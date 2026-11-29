import { useFirewallSelftest } from "../../api/hooks/helper";
import type { FirewallSelftest } from "../../api/types";
import { QueryBoundary, Skeleton, StatusPill, Text, Visible } from "../../components";
import { firewallSelftestMeta } from "../../design/tone";

/** `HH:MM` in the viewer's own time zone, the way the page says when the test started. */
export function clockOf(iso: string | null | undefined): string {
  const date = new Date(iso ?? "");
  if (Number.isNaN(date.getTime())) {
    return "";
  }
  return date.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
}

/** The sentence beside the pill: when it started or ran, or why it failed. */
export function selftestSentence(test: FirewallSelftest): string {
  switch (test.state) {
    case "running":
      return `running since ${clockOf(test.since)} (usually about ${test.expected_minutes} minutes); only the firewall actions wait for it`;
    case "not_started":
      return `waiting to start after the agent is enrolled and running (usually about ${test.expected_minutes} minutes); only the firewall actions wait for it`;
    case "passed":
      return `passed at ${clockOf(test.at)}`;
    case "failed":
      return `failed: ${test.reason ?? "no reason given"}; the firewall actions stay off, everything else works`;
    default:
      return "not reported by this host's agent";
  }
}

/**
 * The firewall self-test of one host in one line: a status pill and a sentence. It is safety
 * state, so it is never folded away.
 */
export function FirewallSelftestLine({ host }: { host: string }) {
  const query = useFirewallSelftest(host);
  return (
    <Visible category="P0" id="hosts.header.firewall-selftest">
      <QueryBoundary
        query={query}
        context="load the firewall self-test"
        loading={<Skeleton shape="rows" count={1} />}
      >
        {(test) => (
          <>
            <StatusPill meta={firewallSelftestMeta(test.state)} />{" "}
            <Text muted size="sm">
              {selftestSentence(test)}
            </Text>
          </>
        )}
      </QueryBoundary>
    </Visible>
  );
}
