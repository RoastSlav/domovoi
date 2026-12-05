/**
 * Loads and changes knowledge (facts, relations, named things) and past work through the typed
 * client. Knowledge has no live topic, so it is read on focus and on the shared 30 s poll; every
 * change refreshes everything under `keys.knowledge`.
 */
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";
import { hostIcon } from "../hosts/tone";
import { useHostList } from "../hosts/queries";
import type { Names } from "./words";

type Fact = Schemas["KnowledgeFactDto"];

/** Pages read at most, so a runaway list cannot hang the page (200 facts a page). */
const MAX_PAGES = 10;

/**
 * The live facts, every page of them; with `q`, the hub's full-text search over live
 * facts instead (best 50).
 */
export function useFacts({ q = "" }: { q?: string } = {}) {
  return useQuery({
    queryKey: [...keys.knowledge, "facts", q],
    placeholderData: keepPreviousData,
    queryFn: async () => {
      if (q.trim()) {
        const page = await unwrap(
          api.GET("/api/v1/knowledge/facts", { params: { query: { q: q.trim(), limit: 50 } } }),
        );
        return page.items;
      }
      const all: Fact[] = [];
      let cursor: string | undefined;
      for (let i = 0; i < MAX_PAGES; i += 1) {
        const page = await unwrap(
          api.GET("/api/v1/knowledge/facts", { params: { query: { limit: 200, cursor } } }),
        );
        all.push(...page.items);
        cursor = page.next_cursor ?? undefined;
        if (!cursor) break;
      }
      return all;
    },
  });
}

/** What one fact replaced or was withdrawn from: the same subject and predicate, no longer live. */
export function useFactHistory(subject: string, predicate: string, enabled: boolean) {
  return useQuery({
    queryKey: [...keys.knowledge, "history", subject, predicate],
    enabled,
    queryFn: async () =>
      (
        await unwrap(
          api.GET("/api/v1/knowledge/facts", {
            params: {
              query: { subject, predicate, status: "superseded,retracted", limit: 50 },
            },
          }),
        )
      ).items,
  });
}

/** Live relations (at most 200: a homelab has far fewer). */
export function useRelations() {
  return useQuery({
    queryKey: [...keys.knowledge, "relations"],
    queryFn: async () =>
      (await unwrap(api.GET("/api/v1/knowledge/relations", { params: { query: { limit: 200 } } })))
        .items,
  });
}

/** The things the owner has named (a service, a share). */
export function useEntities() {
  return useQuery({
    queryKey: [...keys.knowledge, "entities"],
    queryFn: () => unwrap(api.GET("/api/v1/knowledge/entities")),
  });
}

/** Host and entity names for reading subjects; empty maps until both have loaded. */
export function useNames(): Names {
  const hosts = useHostList();
  const entities = useEntities();
  return useMemo(
    () => ({
      hosts: new Map((hosts.data ?? []).map((h) => [h.id, h.name])),
      entities: new Map((entities.data ?? []).map((e) => [e.id, e.name])),
      icons: new Map((hosts.data ?? []).map((h) => [h.id, hostIcon(h)])),
    }),
    [hosts.data, entities.data],
  );
}

/** Finished operations matching words, across every host or on one. */
export function usePastWork(q: string, host: string) {
  return useQuery({
    queryKey: [...keys.knowledge, "past", q, host],
    placeholderData: keepPreviousData,
    queryFn: () =>
      unwrap(
        api.GET("/api/v1/experience/search", {
          params: {
            query: host ? { q, scope: "host", host, limit: 50 } : { q, scope: "global", limit: 50 },
          },
        }),
      ),
  });
}

type FactAction = { id: string; body: Schemas["KnowledgeFactAction"] };

/** Every change to knowledge; each refreshes knowledge (and host pages, which read facts). */
export function useKnowledgeCommands() {
  const client = useQueryClient();
  const settle = () => {
    void client.invalidateQueries({ queryKey: keys.knowledge });
    void client.invalidateQueries({ queryKey: [...keys.hosts, "paths"] });
  };
  return {
    assert: useMutation({
      mutationFn: (body: Schemas["KnowledgeFactInput"]) =>
        unwrap(api.POST("/api/v1/knowledge/facts", { body })),
      onSuccess: settle,
    }),
    accept: useMutation({
      mutationFn: ({ id, body }: FactAction) =>
        unwrap(api.POST("/api/v1/knowledge/facts/{id}/accept", { params: { path: { id } }, body })),
      onSuccess: settle,
    }),
    verify: useMutation({
      mutationFn: ({ id, body }: FactAction) =>
        unwrap(api.POST("/api/v1/knowledge/facts/{id}/verify", { params: { path: { id } }, body })),
      onSuccess: settle,
    }),
    retract: useMutation({
      mutationFn: ({ id, version }: { id: string; version: number }) =>
        unwrap(
          api.POST("/api/v1/knowledge/facts/{id}/retract", {
            params: { path: { id } },
            body: { expected_version: version },
          }),
        ),
      onSuccess: settle,
    }),
    link: useMutation({
      mutationFn: (body: Schemas["RelationInput"]) =>
        unwrap(api.POST("/api/v1/knowledge/relations", { body })),
      onSuccess: settle,
    }),
    adoptRelation: useMutation({
      mutationFn: (id: string) =>
        unwrap(api.POST("/api/v1/knowledge/relations/{id}/accept", { params: { path: { id } } })),
      onSuccess: settle,
    }),
    unlink: useMutation({
      mutationFn: ({ id, version }: { id: string; version: number }) =>
        unwrap(
          api.POST("/api/v1/knowledge/relations/{id}/retract", {
            params: { path: { id } },
            body: { expected_version: version },
          }),
        ),
      onSuccess: settle,
    }),
    name: useMutation({
      mutationFn: (body: Schemas["EntityCreate"]) =>
        unwrap(api.POST("/api/v1/knowledge/entities", { body })),
      onSuccess: settle,
    }),
    forget: useMutation({
      mutationFn: ({ id, version }: { id: string; version: number }) =>
        unwrap(
          api.DELETE("/api/v1/knowledge/entities/{id}", {
            params: { path: { id }, query: { expected_version: version } },
          }),
        ),
      onSuccess: settle,
    }),
  };
}
