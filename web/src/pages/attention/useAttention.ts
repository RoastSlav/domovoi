/** Loads everything that may wait for the owner and builds one list from it. */
import { useMemo } from "react";
import {
  useActionIncidents,
  useAdvisories,
  useHosts,
  useOpenOperations,
  useOperationDetails,
} from "./data";
import { buildAttention, type AttentionItem } from "./items";

/** The combined state of the attention queries. */
export type AttentionState = {
  items: AttentionItem[];
  isLoading: boolean;
  error: unknown;
  retry: () => void;
  /** When the freshest of the queries last answered, ms since the epoch. */
  updatedAt: number;
  operations: ReturnType<typeof useOpenOperations>;
  hosts: ReturnType<typeof useHosts>;
  incidents: ReturnType<typeof useActionIncidents>;
};

/** Everything that waits for the owner, plus the queries it came from. */
export function useAttention(): AttentionState {
  const operations = useOpenOperations();
  const hosts = useHosts();
  const incidents = useActionIncidents();
  const advisories = useAdvisories();

  const approvalIds = useMemo(
    () =>
      (operations.data ?? []).filter((op) => op.status === "waiting_approval").map((op) => op.id),
    [operations.data],
  );
  const details = useOperationDetails(approvalIds);

  const queries = [operations, hosts, incidents, advisories];
  const failed = queries.find((query) => query.isError);
  const isLoading = queries.some((query) => query.isPending);

  const items = useMemo(
    () =>
      buildAttention({
        operations: operations.data ?? [],
        hosts: hosts.data ?? [],
        incidents: incidents.data?.items ?? [],
        advisories: advisories.data ?? [],
        details,
      }),
    [operations.data, hosts.data, incidents.data, advisories.data, details],
  );

  return {
    items,
    isLoading,
    error: failed?.error ?? null,
    retry: () => {
      for (const query of queries) {
        if (query.isError) void query.refetch();
      }
    },
    updatedAt: Math.max(...queries.map((query) => query.dataUpdatedAt)),
    operations,
    hosts,
    incidents,
  };
}
