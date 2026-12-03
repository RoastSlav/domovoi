/**
 * What the policy pages need to say a rule in words: host names by id and every action the
 * fleet knows (from each host's capabilities), with its title, category and effect.
 */
import { useQueries } from "@tanstack/react-query";
import { useMemo } from "react";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";
import { useHostList } from "../hosts/queries";
import type { Names } from "./words";

type Host = Schemas["HostDto"];

/** One action a rule can name, as the fleet reports it. */
export type Action = {
  contract: string;
  title: string;
  category: string;
  effect: string;
  /** What the action is pointed at (`unit`, `container`, `networksource`, `host`). */
  targetKind: string;
  /** Hosts that report it. */
  hosts: string[];
};

/** The contracts a policy permit can ever run unattended; everything else is only recorded. */
export const UNATTENDED = new Set(["unit.restart", "firewall.block_source"]);

/** Host names, contract titles and the action catalogue, loading together. */
export function usePolicyNames() {
  const hosts = useHostList();
  const caps = useQueries({
    queries: (hosts.data ?? []).map((h) => ({
      queryKey: [...keys.hosts, "capabilities", h.name],
      staleTime: 60_000,
      queryFn: () =>
        unwrap(
          api.GET("/api/v1/hosts/{name}/capabilities", { params: { path: { name: h.name } } }),
        ),
    })),
  });
  const capsKey = caps.map((c) => c.dataUpdatedAt).join(",");

  const value = useMemo(() => {
    const actions = new Map<string, Action>();
    caps.forEach((c, i) => {
      const host = hosts.data?.[i];
      for (const e of c.data?.entries ?? []) {
        const known = actions.get(e.contract) ?? {
          contract: e.contract,
          title: e.title,
          category: e.category,
          effect: e.effect,
          targetKind: e.target_kind,
          hosts: [],
        };
        if (host) known.hosts.push(host.id);
        actions.set(e.contract, known);
      }
    });
    const names: Names = {
      hosts: new Map((hosts.data ?? []).map((h: Host) => [h.id, h.name])),
      contracts: new Map([...actions.values()].map((a) => [a.contract, a.title])),
    };
    return {
      names,
      actions: [...actions.values()].sort((a, b) => a.title.localeCompare(b.title)),
    };
    // capsKey stands for the capability answers, which change identity on every render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hosts.data, capsKey]);

  return { ...value, hosts };
}
