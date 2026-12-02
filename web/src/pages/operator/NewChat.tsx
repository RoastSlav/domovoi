/**
 * Starting a conversation: what it is about is chosen first and cannot change afterwards. Every
 * host is one wide card (it answers from the summary of every host); each host is a card with its
 * machine tile and whether its agent is connected. The choice is said again on the band at the
 * bottom, beside Start chat, where the composer will be.
 */
import { useId, useState } from "react";
import type { Schemas } from "../../api/client";
import { DomovoiMark } from "../../ui/Domovoi";
import { Icon, type IconName } from "../../ui/icons";
import { Button } from "../../ui/kit";
import { StitchedTile } from "../../ui/Stitch";
import { LoadError, Loading, describeError } from "../../ui/states";
import { hostIcon } from "../hosts/tone";
import { GLOBAL_NOTE } from "./ConversationView";
import { useCreateConversation, useHosts } from "./data";
import { hostPresence } from "./tone";
import styles from "./NewChat.module.css";

const ALL = "\u0000all";

/** One choice: a radio drawn as a card with its tile, name and a line under it. */
function Choice({
  group,
  checked,
  onChoose,
  icon,
  name,
  wide = false,
  children,
}: {
  group: string;
  checked: boolean;
  onChoose: () => void;
  icon: IconName;
  name: string;
  wide?: boolean;
  children: React.ReactNode;
}) {
  return (
    <label className={`${styles.choice} ${wide ? styles.wide : ""}`}>
      <input
        type="radio"
        name={group}
        checked={checked}
        onChange={onChoose}
        className="visually-hidden"
      />
      <StitchedTile tone={checked ? "red" : "soft"} label={name}>
        <Icon name={icon} size={18} />
      </StitchedTile>
      <span className={styles.words}>
        <span className={styles.name}>{name}</span>
        <span className={styles.line}>{children}</span>
      </span>
      <Icon name="check" size={16} className={styles.tick} />
    </label>
  );
}

function presenceOf(host: Schemas["HostDto"]) {
  const presence = hostPresence(host.connected);
  return (
    <span className={styles[`presence_${presence.tone}`]}>
      <Icon name={presence.icon} size={12} />
      {presence.word}
    </span>
  );
}

/** Asks what the chat is about, then creates the conversation and hands back its id. */
export function NewChat({
  onCreated,
  onCancel,
  compact = false,
}: {
  onCreated: (id: string) => void;
  onCancel?: () => void;
  /** In the side panel, whose header already carries the Operator's mark. */
  compact?: boolean;
}) {
  const hosts = useHosts();
  const create = useCreateConversation();
  const [choice, setChoice] = useState<string>(ALL);
  const group = useId();
  const titleId = useId();

  const start = () => {
    const scope =
      choice === ALL ? ({ kind: "global" } as const) : ({ kind: "host", host: choice } as const);
    create.mutate(scope, { onSuccess: (conversation) => onCreated(conversation.id) });
  };

  return (
    <form
      className={`${styles.newChat} ${compact ? styles.compact : ""}`}
      aria-labelledby={titleId}
      onSubmit={(event) => {
        event.preventDefault();
        start();
      }}
    >
      <header className={styles.head}>
        {!compact && (
          <span className={styles.badge} aria-hidden="true">
            <DomovoiMark size={22} />
          </span>
        )}
        <div className={styles.titles}>
          <h2 id={titleId}>What is this chat about?</h2>
          <p>It stays fixed for the whole conversation. The Operator only reads; it never acts.</p>
        </div>
      </header>
      <div className={styles.body}>
        <fieldset className={styles.fieldset} aria-labelledby={titleId}>
          <Choice
            group={group}
            checked={choice === ALL}
            onChoose={() => setChoice(ALL)}
            icon="hosts"
            name="All hosts"
            wide
          >
            {GLOBAL_NOTE}
          </Choice>
          <p className={styles.groupLabel}>Or one host, which it can read in full</p>
          {hosts.isPending && <Loading label="Loading hosts" delay={300} />}
          {hosts.isError && <LoadError error={hosts.error} onRetry={() => void hosts.refetch()} />}
          <div className={styles.grid}>
            {hosts.data?.map((host) => (
              <Choice
                key={host.id}
                group={group}
                checked={choice === host.name}
                onChoose={() => setChoice(host.name)}
                icon={hostIcon(host)}
                name={host.name}
              >
                {presenceOf(host)}
              </Choice>
            ))}
          </div>
        </fieldset>
      </div>
      <div className={styles.band}>
        <span className={styles.said}>
          {choice === ALL ? "Asking about all hosts" : `Asking about ${choice}`} · read-only
        </span>
        {onCancel && (
          <Button variant="link" onClick={onCancel}>
            Cancel
          </Button>
        )}
        <Button
          type="submit"
          variant="primary"
          icon="operator"
          disabledReason={create.isPending ? "Starting…" : undefined}
        >
          Start chat
        </Button>
        {create.isError && (
          <p className={styles.error} role="alert">
            {describeError(create.error)}
          </p>
        )}
      </div>
    </form>
  );
}
