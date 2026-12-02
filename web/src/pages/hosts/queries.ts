/**
 * Loads and changes hosts through the typed client. Hosts have no live topic, so presence polls
 * every 10 s; the rest is read when its tab opens. Every key sits under `keys.hosts`.
 */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";

/** How often presence is read again: an agent counts as silent after 30 s. */
const PRESENCE_MS = 10_000;

const path = (name: string) => ({ params: { path: { name } } });

/** Every host, sorted by name, polled for presence. */
export function useHostList() {
  return useQuery({
    queryKey: [...keys.hosts, "list"],
    queryFn: () => unwrap(api.GET("/api/v1/hosts")),
    refetchInterval: PRESENCE_MS,
  });
}

/** One host with its latest facts and the facts it stopped reporting. */
export function useHost(name: string) {
  return useQuery({
    queryKey: [...keys.hosts, "detail", name],
    queryFn: () => unwrap(api.GET("/api/v1/hosts/{name}", path(name))),
    refetchInterval: PRESENCE_MS,
  });
}

/** What the host is, as the hub profiled it (system, hardware, services). */
export function useProfile(name: string) {
  return useQuery({
    queryKey: [...keys.hosts, "profile", name],
    queryFn: () => unwrap(api.GET("/api/v1/hosts/{name}/profile", path(name))),
    retry: false,
  });
}

/** The host's checks: what the agent reports and what the hub overrides. */
export function useChecks(name: string) {
  return useQuery({
    queryKey: [...keys.hosts, "checks", name],
    queryFn: () => unwrap(api.GET("/api/v1/hosts/{name}/checks", path(name))),
  });
}

/** Whether the host's container runtime is on, and who decides. */
export function useDocker(name: string) {
  return useQuery({
    queryKey: [...keys.hosts, "docker", name],
    queryFn: () => unwrap(api.GET("/api/v1/hosts/{name}/docker", path(name))),
  });
}

/** The host's skills with their switches. */
export function useSkills(name: string) {
  return useQuery({
    queryKey: [...keys.hosts, "skills", name],
    queryFn: () => unwrap(api.GET("/api/v1/hosts/{name}/skills", path(name))),
  });
}

/** Everything the hub could ask this host to do, and why each is or is not available. */
export function useCapabilities(name: string) {
  return useQuery({
    queryKey: [...keys.hosts, "capabilities", name],
    queryFn: () => unwrap(api.GET("/api/v1/hosts/{name}/capabilities", path(name))),
  });
}

/** What the host lets run without a person (its ceiling), set only on the host. */
export function useCeiling(name: string) {
  return useQuery({
    queryKey: [...keys.hosts, "ceiling", name],
    queryFn: () => unwrap(api.GET("/api/v1/hosts/{name}/ceiling", path(name))),
  });
}

/** The helper's trust: key, pin and attestation. */
export function useHelper(name: string) {
  return useQuery({
    queryKey: [...keys.hosts, "helper", name],
    queryFn: () => unwrap(api.GET("/api/v1/hosts/{name}/helper", path(name))),
  });
}

/** The ways the owner reaches this host, which a block must never cut. */
export function useManagementPaths(name: string) {
  return useQuery({
    queryKey: [...keys.hosts, "paths", name],
    queryFn: () => unwrap(api.GET("/api/v1/knowledge/hosts/{name}/management-paths", path(name))),
  });
}

/** Containment readiness and the blocks held on this host. */
export function useContainment(name: string) {
  return useQuery({
    queryKey: [...keys.hosts, "containment", name],
    queryFn: () => unwrap(api.GET("/api/v1/hosts/{name}/containment", path(name))),
  });
}

/** The firewall self-test that must pass before blocks are offered. */
export function useSelftest(name: string) {
  return useQuery({
    queryKey: [...keys.hosts, "selftest", name],
    queryFn: () => unwrap(api.GET("/api/v1/hosts/{name}/firewall-selftest", path(name))),
  });
}

/** The agent's own log, read from the host on request. */
export function useAgentLog(name: string, level: string, lines: number, follow = false) {
  return useQuery({
    queryKey: [...keys.hosts, "log", name, level, lines],
    queryFn: () =>
      unwrap(
        api.GET("/api/v1/hosts/{name}/logs", {
          params: { path: { name }, query: { level, lines } },
        }),
      ),
    retry: false,
    // Following reads the log again every few seconds; otherwise only when asked.
    refetchInterval: follow ? 4000 : false,
    placeholderData: (previous) => previous,
  });
}

/** Advisories, for the ones about this host. */
export function useAdvisories() {
  return useQuery({
    queryKey: [...keys.advisories, "list"],
    queryFn: () => unwrap(api.GET("/api/v1/advisories")),
  });
}

/** The commands a host takes; each refreshes the host queries when it lands. */
export function useHostCommands(name: string) {
  const client = useQueryClient();
  const settle = () => client.invalidateQueries({ queryKey: keys.hosts });
  return {
    invite: useMutation({
      mutationFn: (host: string) => unwrap(api.POST("/api/v1/hosts/{name}/enrollment", path(host))),
      onSuccess: settle,
    }),
    revoke: useMutation({
      mutationFn: (confirm: string) =>
        unwrap(api.POST("/api/v1/hosts/{name}/revoke", { ...path(name), body: { confirm } })),
      onSuccess: settle,
    }),
    saveChecks: useMutation({
      mutationFn: (overrides: Schemas["HostChecksUpdate"]["overrides"]) =>
        unwrap(api.PUT("/api/v1/hosts/{name}/checks", { ...path(name), body: { overrides } })),
      onSettled: settle,
    }),
    setIcon: useMutation({
      mutationFn: (icon: string | null) =>
        unwrap(api.PUT("/api/v1/hosts/{name}/icon", { ...path(name), body: { icon } })),
      onSettled: settle,
    }),
    saveDocker: useMutation({
      mutationFn: (enabled: boolean | null) =>
        unwrap(api.PUT("/api/v1/hosts/{name}/docker", { ...path(name), body: { enabled } })),
      onSettled: settle,
    }),
    setSkill: useMutation({
      mutationFn: ({ skill, enabled }: { skill: string; enabled: boolean }) =>
        unwrap(
          api.PUT("/api/v1/hosts/{name}/skills/{skill}", {
            params: { path: { name, skill } },
            body: { enabled },
          }),
        ),
      onSettled: settle,
    }),
    pin: useMutation({
      mutationFn: (body: Schemas["PinKeyRequest"]) =>
        unwrap(api.PUT("/api/v1/hosts/{name}/helper/key", { ...path(name), body })),
      onSuccess: settle,
    }),
    unpin: useMutation({
      mutationFn: (password: string) =>
        unwrap(
          api.DELETE("/api/v1/hosts/{name}/helper/key", { ...path(name), body: { password } }),
        ),
      onSuccess: settle,
    }),
    recheck: useMutation({
      mutationFn: () => unwrap(api.POST("/api/v1/hosts/{name}/helper/recheck", path(name))),
      onSuccess: settle,
    }),
    confirmPath: useMutation({
      mutationFn: ({ id, body }: { id: string; body: Schemas["KnowledgeFactAction"] }) =>
        unwrap(
          api.POST("/api/v1/knowledge/facts/{id}/confirm", { params: { path: { id } }, body }),
        ),
      onSuccess: settle,
    }),
    collectProfile: useMutation({
      mutationFn: () => unwrap(api.POST("/api/v1/hosts/{name}/profile", path(name))),
      onSuccess: (profile) => {
        client.setQueryData([...keys.hosts, "profile", name], profile);
        return settle();
      },
    }),
    refreshContainment: useMutation({
      mutationFn: () => unwrap(api.POST("/api/v1/hosts/{name}/containment/refresh", path(name))),
      onSuccess: settle,
    }),
  };
}
