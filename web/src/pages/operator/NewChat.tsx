/** Starting a conversation: the scope is chosen first and cannot change afterwards. */
import { useId, useState } from "react";
import { Button } from "../../ui/kit";
import { Icon } from "../../ui/icons";
import { LoadError, Loading, describeError } from "../../ui/states";
import { useCreateConversation, useHosts } from "./data";
import { GLOBAL_NOTE } from "./ConversationView";
import { hostPresence } from "./tone";
import styles from "./NewChat.module.css";

const ALL = "\u0000all";

/** Asks for the scope, then creates the conversation and hands back its id. */
export function NewChat({
  onCreated,
  onCancel,
}: {
  onCreated: (id: string) => void;
  onCancel?: () => void;
}) {
  const hosts = useHosts();
  const create = useCreateConversation();
  const [choice, setChoice] = useState<string>(ALL);
  const name = useId();

  const start = () => {
    const scope =
      choice === ALL ? ({ kind: "global" } as const) : ({ kind: "host", host: choice } as const);
    create.mutate(scope, { onSuccess: (conversation) => onCreated(conversation.id) });
  };

  return (
    <form
      className={styles.newChat}
      onSubmit={(event) => {
        event.preventDefault();
        start();
      }}
    >
      <fieldset className={styles.fieldset}>
        <legend className={styles.legend}>What is this chat about?</legend>
        <p className={styles.hint}>The scope stays fixed for the whole conversation.</p>
        <ul className={styles.options}>
          <li>
            <label className={styles.option}>
              <input
                type="radio"
                name={name}
                checked={choice === ALL}
                onChange={() => setChoice(ALL)}
              />
              <Icon name="hosts" />
              <span className={styles.optionName}>All hosts</span>
            </label>
          </li>
          {hosts.data?.map((host) => {
            const presence = hostPresence(host.connected);
            return (
              <li key={host.id}>
                <label className={styles.option}>
                  <input
                    type="radio"
                    name={name}
                    checked={choice === host.name}
                    onChange={() => setChoice(host.name)}
                  />
                  <Icon name="hostServer" />
                  <span className={styles.optionName}>{host.name}</span>
                  <span className={styles[`presence_${presence.tone}`]}>
                    <Icon name={presence.icon} size={12} />
                    {presence.word}
                  </span>
                </label>
              </li>
            );
          })}
        </ul>
        {hosts.isPending && <Loading label="Loading hosts" />}
        {hosts.isError && <LoadError error={hosts.error} onRetry={() => void hosts.refetch()} />}
        {choice === ALL && <p className={styles.hint}>{GLOBAL_NOTE}</p>}
      </fieldset>
      <div className={styles.actions}>
        <Button
          type="submit"
          variant="primary"
          icon="operator"
          disabledReason={create.isPending ? "Starting…" : undefined}
        >
          Start chat
        </Button>
        {onCancel && <Button onClick={onCancel}>Cancel</Button>}
      </div>
      {create.isError && (
        <p className={styles.error} role="alert">
          {describeError(create.error)}
        </p>
      )}
    </form>
  );
}
