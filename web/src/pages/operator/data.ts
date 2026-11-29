/** Loading and changing Operator conversations. Every call goes through the typed client. */
import {
  keepPreviousData,
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";

/** One conversation with its messages. */
export type Conversation = Schemas["ConversationDetailDto"];
/** One message of a conversation. */
export type Message = Schemas["MessageDto"];
/** The scope a new conversation is created with: all hosts, or one host by name. */
export type NewScope = { kind: "global" } | { kind: "host"; host: string };

/** Query keys for this area. */
export const operatorKeys = {
  list: [...keys.conversations, "list"] as const,
  latest: [...keys.conversations, "latest"] as const,
  detail: (id: string) => [...keys.conversations, "detail", id] as const,
  host: (name: string) => [...keys.hosts, "detail", name] as const,
  operation: (id: string) => [...keys.operations, "detail", id] as const,
};

const PAGE_SIZE = 30;

/** The conversations, newest first, a page at a time. */
export function useConversationList() {
  return useInfiniteQuery({
    queryKey: operatorKeys.list,
    initialPageParam: null as string | null,
    queryFn: ({ pageParam }) =>
      unwrap(
        api.GET("/api/v1/conversations", {
          params: { query: { limit: PAGE_SIZE, ...(pageParam ? { cursor: pageParam } : {}) } },
        }),
      ),
    getNextPageParam: (page) => page.next_cursor ?? null,
  });
}

/** The most recent conversation, or null when there is none. */
export function useLatestConversation() {
  return useQuery({
    queryKey: operatorKeys.latest,
    queryFn: async () => {
      const page = await unwrap(
        api.GET("/api/v1/conversations", { params: { query: { limit: 1 } } }),
      );
      return page.items[0] ?? null;
    },
  });
}

/** Whether a conversation has an answer being written. */
export function isAnswering(conversation: Conversation | undefined): boolean {
  if (!conversation) {
    return false;
  }
  return (
    Boolean(conversation.turn_in_progress) ||
    conversation.messages.some((m) => m.status === "pending")
  );
}

/** One conversation. While an answer is written it also polls, in case live frames were missed. */
export function useConversation(id: string, enabled = true) {
  return useQuery({
    queryKey: operatorKeys.detail(id),
    // Switching chats keeps the current one on screen until the next has loaded.
    placeholderData: keepPreviousData,
    enabled: enabled && id !== "",
    queryFn: () => unwrap(api.GET("/api/v1/conversations/{id}", { params: { path: { id } } })),
    refetchInterval: (query) => (isAnswering(query.state.data) ? 5_000 : 30_000),
  });
}

/** Loads a conversation ahead of a click, so switching to it is instant. */
export function usePrefetchConversation() {
  const client = useQueryClient();
  return (id: string) =>
    void client.prefetchQuery({
      queryKey: operatorKeys.detail(id),
      queryFn: () => unwrap(api.GET("/api/v1/conversations/{id}", { params: { path: { id } } })),
      staleTime: 10_000,
    });
}

/** The hosts, for choosing a scope. */
export function useHosts() {
  return useQuery({ queryKey: keys.hosts, queryFn: () => unwrap(api.GET("/api/v1/hosts")) });
}

/** One host with its latest facts. */
export function useHost(name: string | null) {
  return useQuery({
    queryKey: operatorKeys.host(name ?? ""),
    enabled: Boolean(name),
    queryFn: () =>
      unwrap(api.GET("/api/v1/hosts/{name}", { params: { path: { name: name ?? "" } } })),
  });
}

/** The operation attached to a conversation. */
export function useOperation(id: string | null | undefined) {
  return useQuery({
    queryKey: operatorKeys.operation(id ?? ""),
    enabled: Boolean(id),
    queryFn: () =>
      unwrap(api.GET("/api/v1/operations/{id}", { params: { path: { id: id ?? "" } } })),
  });
}

function useRefresh(id?: string) {
  const client = useQueryClient();
  return () => {
    if (id) {
      void client.invalidateQueries({ queryKey: operatorKeys.detail(id) });
    }
    void client.invalidateQueries({ queryKey: operatorKeys.list });
    void client.invalidateQueries({ queryKey: operatorKeys.latest });
  };
}

/** Starts a conversation with a fixed scope. */
export function useCreateConversation() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: (scope: NewScope) => unwrap(api.POST("/api/v1/conversations", { body: { scope } })),
    onSuccess: refresh,
  });
}

/** Asks a question. The same turn id sent again changes nothing, so a failed send can be repeated. */
export function useSendMessage(id: string) {
  const refresh = useRefresh(id);
  return useMutation({
    mutationFn: (body: { turn: string; text: string }) =>
      unwrap(api.POST("/api/v1/conversations/{id}/messages", { params: { path: { id } }, body })),
    onSuccess: refresh,
  });
}

/** Stops the answer being written. */
export function useCancelTurn(id: string) {
  const refresh = useRefresh(id);
  return useMutation({
    mutationFn: (turn: string) =>
      unwrap(
        api.POST("/api/v1/conversations/{id}/turns/{turn}/cancel", {
          params: { path: { id, turn } },
        }),
      ),
    onSuccess: refresh,
  });
}

/** Asks again after an answer failed or was stopped. */
export function useRetryMessage(id: string) {
  const refresh = useRefresh(id);
  return useMutation({
    mutationFn: (message: string) =>
      unwrap(
        api.POST("/api/v1/conversations/{id}/messages/{message}/retry", {
          params: { path: { id, message } },
        }),
      ),
    onSuccess: refresh,
  });
}

/** Deletes a conversation for good. */
export function useDeleteConversation(id: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () =>
      unwrap(api.DELETE("/api/v1/conversations/{id}", { params: { path: { id } } })),
    onSuccess: () => {
      client.removeQueries({ queryKey: operatorKeys.detail(id) });
      void client.invalidateQueries({ queryKey: operatorKeys.list });
      void client.invalidateQueries({ queryKey: operatorKeys.latest });
    },
  });
}
