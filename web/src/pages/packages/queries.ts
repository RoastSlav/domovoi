/**
 * Loads and changes packages through the typed client. Packages have no live topic, so a job
 * polls while any of its hosts is still at work, and the rest is read on focus. Every key sits
 * under `keys.packages`; a host's installed packages also sit under `keys.hosts` for its page.
 */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef } from "react";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";
import { jobActive } from "./tone";

/** How often a job with unfinished hosts is read again. */
const WORKING_MS = 2_000;

type Job = Schemas["InstallJobDto"];

const poll = (jobs: Job[] | undefined) => (jobs?.some(jobActive) ? WORKING_MS : false);

/**
 * Once work that was running has finished, reads everything packages show again: a finished job
 * changes which hosts have a package and their skills, which nothing else polls.
 */
function useRefreshWhenDone(running: boolean | undefined) {
  const client = useQueryClient();
  const was = useRef(running);
  useEffect(() => {
    if (was.current === true && running === false) {
      void client.invalidateQueries({ queryKey: keys.packages });
      void client.invalidateQueries({ queryKey: [...keys.hosts, "skills"] });
    }
    was.current = running;
  }, [running, client]);
}

/** Whether packages are on, the store's limits and the owner keys. */
export function usePackagesStatus() {
  return useQuery({
    queryKey: [...keys.packages, "status"],
    queryFn: () => unwrap(api.GET("/api/v1/packages/status")),
  });
}

/** Every imported package. */
export function usePackages() {
  return useQuery({
    queryKey: [...keys.packages, "list"],
    queryFn: () => unwrap(api.GET("/api/v1/packages")),
  });
}

/** One imported package with the hosts that have it. */
export function usePackage(name: string, version: string) {
  return useQuery({
    queryKey: [...keys.packages, "detail", name, version],
    queryFn: () =>
      unwrap(api.GET("/api/v1/packages/{name}/{version}", { params: { path: { name, version } } })),
  });
}

/** Install jobs, newest first: `active` or `finished`, optionally for one host or package. */
export function useJobs(status: "active" | "finished", filter: { hostId?: string; name?: string }) {
  const query = useQuery({
    queryKey: [...keys.packages, "jobs", status, filter.hostId ?? "", filter.name ?? ""],
    queryFn: () =>
      unwrap(
        api.GET("/api/v1/packages/jobs", {
          params: {
            query: {
              status,
              host_id: filter.hostId || undefined,
              name: filter.name || undefined,
              limit: status === "active" ? 50 : 20,
            },
          },
        }),
      ),
    refetchInterval: (q) => poll(q.state.data?.items),
  });
  useRefreshWhenDone(query.data ? query.data.items.some(jobActive) : undefined);
  return query;
}

/** One job with every attempt on every host, polled while it works. */
export function useJob(id: string) {
  const query = useQuery({
    queryKey: [...keys.packages, "job", id],
    queryFn: () => unwrap(api.GET("/api/v1/packages/jobs/{id}", { params: { path: { id } } })),
    refetchInterval: (q) => poll(q.state.data ? [q.state.data] : undefined),
  });
  useRefreshWhenDone(query.data ? jobActive(query.data) : undefined);
  return query;
}

/** What a host has installed, as the hub last saw it. */
export function useHostPackages(name: string, enabled = true) {
  return useQuery({
    queryKey: [...keys.packages, "host", name],
    enabled: enabled && name !== "",
    queryFn: () => unwrap(api.GET("/api/v1/hosts/{name}/packages", { params: { path: { name } } })),
  });
}

/** The plan for installing or uninstalling on some hosts; read only, asked for on each change. */
export function usePlan(body: Schemas["PlanRequestDto"] | null) {
  return useQuery({
    queryKey: [...keys.packages, "plan", body],
    enabled: body !== null && body.host_ids.length > 0,
    retry: false,
    queryFn: () =>
      unwrap(api.POST("/api/v1/packages/jobs/plan", { body: body as Schemas["PlanRequestDto"] })),
  });
}

/** The two files an import sends. */
export type ImportFiles = { archive: File; signature: File };

/** Every change to packages; each refreshes the package queries (and host skills) when it lands. */
export function usePackageCommands() {
  const client = useQueryClient();
  const settle = () => {
    void client.invalidateQueries({ queryKey: keys.packages });
    void client.invalidateQueries({ queryKey: [...keys.hosts, "skills"] });
  };
  return {
    importPackage: useMutation({
      mutationFn: ({ archive, signature }: ImportFiles) => {
        const form = new FormData();
        form.append("archive", archive);
        form.append("signature", signature);
        return unwrap(
          api.POST("/api/v1/packages/import", {
            body: form as never,
            bodySerializer: (b: unknown) => b as FormData,
          }),
        );
      },
      onSuccess: settle,
    }),
    remove: useMutation({
      mutationFn: ({ name, version }: { name: string; version: string }) =>
        unwrap(
          api.DELETE("/api/v1/packages/{name}/{version}", { params: { path: { name, version } } }),
        ),
      // The deleted package's own page is left behind, so its detail is dropped, not read again.
      onSuccess: (_, { name, version }) => {
        client.removeQueries({ queryKey: [...keys.packages, "detail", name, version] });
        settle();
      },
    }),
    create: useMutation({
      mutationFn: (body: Schemas["CreateJobRequestDto"]) =>
        unwrap(api.POST("/api/v1/packages/jobs", { body })),
      onSuccess: settle,
    }),
    retry: useMutation({
      mutationFn: ({
        job,
        host,
        body,
      }: {
        job: string;
        host: string;
        body: Schemas["RetryRequestDto"];
      }) =>
        unwrap(
          api.POST("/api/v1/packages/jobs/{id}/targets/{host_id}/retry", {
            params: { path: { id: job, host_id: host } },
            body,
          }),
        ),
      onSuccess: settle,
    }),
    cancel: useMutation({
      mutationFn: ({ job, host }: { job: string; host: string }) =>
        unwrap(
          api.POST("/api/v1/packages/jobs/{id}/targets/{host_id}/cancel", {
            params: { path: { id: job, host_id: host } },
          }),
        ),
      onSuccess: settle,
    }),
    refresh: useMutation({
      mutationFn: (name: string) =>
        unwrap(api.POST("/api/v1/hosts/{name}/packages/refresh", { params: { path: { name } } })),
      onSuccess: settle,
    }),
    setSkills: useMutation({
      mutationFn: ({
        host,
        name,
        body,
      }: {
        host: string;
        name: string;
        body: Schemas["PackageSkillsRequestDto"];
      }) =>
        unwrap(
          api.PUT("/api/v1/hosts/{name}/packages/{package}/skills", {
            params: { path: { name: host, package: name } },
            body,
          }),
        ),
      onSuccess: settle,
    }),
  };
}
