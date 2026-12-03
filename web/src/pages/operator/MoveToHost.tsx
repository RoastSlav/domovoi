/**
 * Moving an all-hosts chat to one host, so later answers may read that host with its
 * read-only tools. The earlier messages stay. One way only: a chat about one host stays there.
 */
import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { api, unwrap } from "../../api/client";
import { Button } from "../../ui/kit";
import { Select } from "../../ui/fields";
import { describeError } from "../../ui/states";
import { hostIcon } from "../hosts/tone";
import { operatorKeys, useHosts } from "./data";
import styles from "./Composer.module.css";

/** Moves conversation `id` to the host named in the mutation. */
export function useMoveToHost(id: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (host: string) =>
      unwrap(
        api.PUT("/api/v1/conversations/{id}/host", {
          params: { path: { id } },
          body: { host },
        }),
      ),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: operatorKeys.detail(id) });
      void client.invalidateQueries({ queryKey: operatorKeys.list });
      void client.invalidateQueries({ queryKey: operatorKeys.latest });
    },
  });
}

/** A host picker and a Move button; offline hosts are named as such. */
export function MoveToHost({
  conversationId,
  blockedReason,
}: {
  conversationId: string;
  /** Why the chat cannot move now, such as an answer still being written. */
  blockedReason?: string;
}) {
  const hosts = useHosts();
  const move = useMoveToHost(conversationId);
  const list = hosts.data ?? [];
  const [picked, setPicked] = useState("");
  if (list.length === 0) return null;
  const chosen = picked || (list.find((h) => h.connected) ?? list[0])?.name || "";
  const options = list.map((h) => ({
    value: h.name,
    label: h.connected ? h.name : `${h.name} (offline)`,
    icon: hostIcon(h),
  }));
  return (
    <div className={styles.move}>
      <Select
        label="Move this chat to"
        hideLabel
        value={chosen}
        options={options}
        onChange={setPicked}
      />
      <Button
        icon="send"
        onClick={() => move.mutate(chosen)}
        disabledReason={move.isPending ? "Moving…" : blockedReason}
      >
        Move to {chosen}
      </Button>
      {move.isError && (
        <span className={styles.error} role="alert">
          {describeError(move.error)}
        </span>
      )}
    </div>
  );
}
