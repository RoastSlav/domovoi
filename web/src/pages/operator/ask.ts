/** Asking the Operator a first question: starts an all-hosts conversation and opens it. */
import { useMutation } from "@tanstack/react-query";
import { api, unwrap } from "../../api/client";
import { useTransitionNavigate } from "../../shell/transition";

/** Starts a conversation, sends `question` and opens the conversation, where the answer flows. */
export function useAskOperator() {
  // Into the conversation with the page-change animation, where it shows the Operator at work.
  const navigate = useTransitionNavigate();
  return useMutation({
    mutationFn: async (question: string) => {
      const conversation = await unwrap(
        api.POST("/api/v1/conversations", { body: { scope: { kind: "global" } } }),
      );
      const path = { params: { path: { id: conversation.id } } };
      try {
        await unwrap(
          api.POST("/api/v1/conversations/{id}/messages", {
            ...path,
            body: { turn: crypto.randomUUID(), text: question },
          }),
        );
      } catch (error) {
        // The question never arrived: do not leave an empty conversation behind for every try.
        await api.DELETE("/api/v1/conversations/{id}", path).catch(() => undefined);
        throw error;
      }
      return conversation.id;
    },
    onSuccess: (id) => navigate(`/operator/${id}`),
  });
}
