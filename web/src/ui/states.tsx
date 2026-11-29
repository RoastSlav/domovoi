/**
 * Loading, error and empty states. A failed request never reads as an empty list, and error
 * text always comes from `describeError`.
 */
import type { ReactNode } from "react";
import { ApiError } from "../api/client";
import { Icon } from "./icons";
import { Button } from "./kit";
import styles from "./states.module.css";

/** Messages the hub sends that read better in the owner's words. */
const PLAIN: Record<string, string> = {
  "triage is not enabled": "The model is not set up on this hub.",
  "orchestration is not enabled": "Operations are not enabled on this hub.",
};

/** The hub's own sentence, as a sentence: capitalised, ending in a full stop. */
function sentence(message: string): string {
  const plain = PLAIN[message] ?? message;
  const text = plain.charAt(0).toUpperCase() + plain.slice(1);
  return /[.!?]$/.test(text) ? text : `${text}.`;
}

/** Plain words for an error from the hub or the network. */
export function describeError(error: unknown): string {
  if (error instanceof ApiError) {
    const said = error.message ? sentence(error.message) : "";
    switch (error.status) {
      case 401:
        return "Your session ended. Sign in again.";
      case 403:
        return said || "That is not allowed.";
      case 404:
        return "It is not there any more.";
      case 409:
        return said || "That is not possible right now.";
      case 429:
        return "Too many tries. Wait a moment and try again.";
      case 503:
        return said || "The hub cannot do that right now.";
      default:
        return said || "The hub answered with an error.";
    }
  }
  if (error instanceof TypeError) {
    return "The hub cannot be reached. Check the connection.";
  }
  return "Something went wrong.";
}

/** Shown while data loads. */
export function Loading({ label = "Loading" }: { label?: string }) {
  return (
    <p className={styles.loading} role="status">
      {label}…
    </p>
  );
}

/** Shown when a load failed, with a retry. */
export function LoadError({ error, onRetry }: { error: unknown; onRetry?: () => void }) {
  return (
    <div className={styles.error} role="alert">
      <Icon name="alert" />
      <span>{describeError(error)}</span>
      {onRetry && (
        <Button variant="link" onClick={onRetry}>
          Try again
        </Button>
      )}
    </div>
  );
}

/** Shown when a list is truly empty. */
export function EmptyState({ children }: { children: ReactNode }) {
  return <p className={styles.empty}>{children}</p>;
}
