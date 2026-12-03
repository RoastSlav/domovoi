/**
 * The answer as it is written: a stream on the conversation's topic carries `live.*` frames (never
 * replayed, may be dropped) and `journal` rows for what was committed. The committed message
 * always wins; the live text is only shown while the stored answer is still pending.
 */
import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useReducer } from "react";
import { operatorKeys } from "./data";

/** One read the Operator is making or has made during the current answer. */
export type LiveTool = { tool: string; finished: boolean; failed: boolean };

/** What is known about the answer being written now. */
export type LiveAnswer = {
  turn: string;
  message: string | null;
  attempt: number;
  text: string;
  tools: LiveTool[];
  ended: boolean;
};

/** One frame from the stream, already parsed. */
export type LiveFrame =
  | { event: "live.start"; data: { turn: string; message: string } }
  | { event: "live.text"; data: { turn: string; attempt: number; text: string } }
  | { event: "live.tool"; data: { turn: string; tool: string; state: string; failed: boolean } }
  | { event: "live.end"; data: { turn: string; status: string } };

function fresh(turn: string, message: string | null = null): LiveAnswer {
  return { turn, message, attempt: 0, text: "", tools: [], ended: false };
}

/** Folds one frame into the live answer. A new turn or attempt starts over. */
export function reduceLive(state: LiveAnswer | null, frame: LiveFrame): LiveAnswer | null {
  const current = state && state.turn === frame.data.turn ? state : fresh(frame.data.turn);
  switch (frame.event) {
    case "live.start":
      return fresh(frame.data.turn, frame.data.message);
    case "live.text":
      if (frame.data.attempt !== current.attempt) {
        return { ...current, attempt: frame.data.attempt, text: frame.data.text };
      }
      return { ...current, text: frame.data.text };
    case "live.tool": {
      const { tool, state: phase, failed } = frame.data;
      if (phase === "started") {
        return { ...current, tools: [...current.tools, { tool, finished: false, failed: false }] };
      }
      const index = current.tools.findLastIndex((t) => t.tool === tool && !t.finished);
      const tools =
        index === -1
          ? [...current.tools, { tool, finished: true, failed }]
          : current.tools.map((t, i) => (i === index ? { tool, finished: true, failed } : t));
      return { ...current, tools };
    }
    case "live.end":
      return frame.data.status === "discarded" ? null : { ...current, ended: true };
    default:
      return current;
  }
}

type Action = LiveFrame | { event: "clear" };

function reducer(state: LiveAnswer | null, action: Action): LiveAnswer | null {
  return action.event === "clear" ? null : reduceLive(state, action);
}

const LIVE_EVENTS = ["live.start", "live.text", "live.tool", "live.end"] as const;

/** Opens the conversation's stream and returns the answer being written, if any. */
export function useLiveAnswer(id: string): LiveAnswer | null {
  const client = useQueryClient();
  const [live, dispatch] = useReducer(reducer, null);

  useEffect(() => {
    dispatch({ event: "clear" });
    if (typeof EventSource === "undefined") {
      return undefined;
    }
    const refetch = () => {
      void client.invalidateQueries({ queryKey: operatorKeys.detail(id) });
      void client.invalidateQueries({ queryKey: operatorKeys.list });
      void client.invalidateQueries({ queryKey: operatorKeys.latest });
    };
    const source = new EventSource(
      `/api/v1/events?topics=${encodeURIComponent(`conversations:${id}`)}`,
      { withCredentials: true },
    );
    for (const name of LIVE_EVENTS) {
      source.addEventListener(name, (event) => {
        try {
          const data = JSON.parse((event as MessageEvent<string>).data) as LiveFrame["data"];
          dispatch({ event: name, data } as LiveFrame);
          if (name === "live.end") {
            refetch();
          }
        } catch {
          refetch();
        }
      });
    }
    source.addEventListener("journal", refetch);
    source.addEventListener("reset", refetch);
    return () => source.close();
  }, [client, id]);

  return live;
}
