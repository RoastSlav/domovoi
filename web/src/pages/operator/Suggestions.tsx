/**
 * What to ask, for a conversation with no questions yet: a few questions that fit its scope.
 * Picking one puts it in the question box to send or change.
 */
import { DomovoiMark } from "../../ui/Domovoi";
import { Icon } from "../../ui/icons";
import { RowButton } from "../../ui/kit";
import styles from "./ConversationView.module.css";

/** Questions that fit a scope. */
export function suggestionsFor(host: string | null): string[] {
  return host
    ? [
        `How is ${host} doing right now?`,
        "Is any disk filling up?",
        "Are any services failing or restarting?",
        "What is using the most memory?",
      ]
    : [
        "How are my hosts doing?",
        "Which host needs attention first?",
        "What changed since yesterday?",
      ];
}

/** The suggestions; `onPick` receives the chosen question. */
export function Suggestions({
  host,
  onPick,
}: {
  host: string | null;
  onPick: (text: string) => void;
}) {
  return (
    <div className={styles.start}>
      <DomovoiMark size={32} />
      <p className={styles.startLead}>
        {host ? `Ask about ${host}.` : "Ask about your hosts."} The Operator reads with read-only
        tools and changes nothing.
      </p>
      <ul className={`${styles.suggestions} stagger`} aria-label="Questions to start with">
        {suggestionsFor(host).map((q) => (
          <li key={q}>
            <RowButton className={styles.suggestion} onClick={() => onPick(q)}>
              <Icon name="question" size={14} />
              {q}
            </RowButton>
          </li>
        ))}
      </ul>
    </div>
  );
}
