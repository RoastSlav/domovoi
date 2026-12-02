/**
 * Notes through the typed client. The hub lists one scope at a time (global notes, or one
 * host's), so "every host" reads the global list and each host's list and merges them, newest
 * first. Words go to the hub's search, which ranks and returns a snippet (best 20).
 */
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, unwrap, type Schemas } from "../../api/client";
import { keys } from "../../api/events";

type Note = Schemas["NoteDto"];

/** A note in a list, with the hub's snippet when it came from a search. */
export type NoteRow = { note: Note; snippet: string | null };

const newestFirst = (a: NoteRow, b: NoteRow) => b.note.updated_at.localeCompare(a.note.updated_at);

/** Notes for one host (with the global ones) or every host, optionally matching words. */
export function useNoteList(hosts: Schemas["HostDto"][], host: string | null, q: string) {
  const words = q.trim();
  return useQuery({
    queryKey: [...keys.notes, "list", host ?? "", words, hosts.map((h) => h.name).join(",")],
    placeholderData: keepPreviousData,
    queryFn: async (): Promise<NoteRow[]> => {
      if (words) {
        const hits = await unwrap(
          api.GET("/api/v1/notes/search", {
            params: { query: { q: words, host: host ?? undefined } },
          }),
        );
        return hits.map((h) => ({ note: h.note, snippet: h.snippet }));
      }
      const scopes = host ? [undefined, host] : [undefined, ...hosts.map((h) => h.name)];
      const lists = await Promise.all(
        scopes.map((h) => unwrap(api.GET("/api/v1/notes", { params: { query: { host: h } } }))),
      );
      return lists
        .flat()
        .map((note) => ({ note, snippet: null }))
        .sort(newestFirst);
    },
  });
}

/** One note. */
export function useNote(id: string, enabled = true) {
  return useQuery({
    queryKey: [...keys.notes, "one", id],
    enabled,
    queryFn: () => unwrap(api.GET("/api/v1/notes/{id}", { params: { path: { id } } })),
  });
}

/** Writing, replacing, deleting and importing notes; each refreshes every note list. */
export function useNoteCommands() {
  const client = useQueryClient();
  const settle = () => void client.invalidateQueries({ queryKey: keys.notes });
  return {
    create: useMutation({
      mutationFn: (body: Schemas["NoteInput"]) => unwrap(api.POST("/api/v1/notes", { body })),
      onSuccess: settle,
    }),
    save: useMutation({
      mutationFn: ({ id, body }: { id: string; body: Schemas["NoteInput"] }) =>
        unwrap(api.PUT("/api/v1/notes/{id}", { params: { path: { id } }, body })),
      onSuccess: settle,
    }),
    remove: useMutation({
      mutationFn: (id: string) =>
        unwrap(api.DELETE("/api/v1/notes/{id}", { params: { path: { id } } })),
      // The deleted note's own page is left behind, so it is dropped, not read again.
      onSuccess: (_, id) => {
        client.removeQueries({ queryKey: [...keys.notes, "one", id] });
        settle();
      },
    }),
    importFiles: useMutation({
      mutationFn: ({ files, host }: { files: File[]; host: string }) => {
        const form = new FormData();
        if (host) form.append("host", host);
        for (const f of files) form.append("files", f);
        return unwrap(
          api.POST("/api/v1/notes/import", {
            body: form as never,
            bodySerializer: (b: unknown) => b as FormData,
          }),
        );
      },
      onSuccess: settle,
    }),
  };
}
