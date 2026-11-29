/**
 * The Operator as a side panel over any page. It shows only the current conversation: the most
 * recent one, or a new one. Escape closes it and focus goes back where it was.
 */
import { useEffect, useRef, useState } from "react";
import { Link } from "react-router";
import { Button, Panel } from "../../ui/kit";
import { LoadError, Loading } from "../../ui/states";
import { ScopeChip } from "./bits";
import { ConversationView } from "./ConversationView";
import { useConversation, useLatestConversation } from "./data";
import { NewChat } from "./NewChat";
import styles from "./OperatorPanel.module.css";

type HeaderProps = {
  id: string | null;
  onClose: () => void;
  onNew?: () => void;
  titleRef: React.RefObject<HTMLHeadingElement | null>;
};

function Header({ id, onClose, onNew, titleRef }: HeaderProps) {
  const detail = useConversation(id ?? "", Boolean(id));
  return (
    <header className={styles.header}>
      <div className={styles.headRow}>
        <h2 id="operator-panel-title" className={styles.title} tabIndex={-1} ref={titleRef}>
          Operator
        </h2>
        <Button
          icon="close"
          onClick={onClose}
          aria-label="Close the Operator"
          className={styles.close}
        />
      </div>
      {(id || onNew) && (
        <div className={styles.subRow}>
          {id && detail.data && <ScopeChip scope={detail.data.scope} />}
          <span className={styles.spacer} />
          {onNew && (
            <Button variant="link" onClick={onNew}>
              New chat
            </Button>
          )}
          {id && (
            <Link className={styles.link} to={`/operator/${id}`} onClick={onClose}>
              Open full page
            </Link>
          )}
        </div>
      )}
    </header>
  );
}

/** The right-side Operator panel. While `closing`, it slides away before the shell removes it. */
export function OperatorPanel({
  onClose,
  closing = false,
}: {
  onClose: () => void;
  closing?: boolean;
}) {
  const latest = useLatestConversation();
  const [chosen, setChosen] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const title = useRef<HTMLHeadingElement>(null);
  const close = useRef(onClose);

  useEffect(() => {
    close.current = onClose;
  }, [onClose]);

  // Runs once per opening: focus moves in, Escape closes, and focus returns on close.
  useEffect(() => {
    const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    title.current?.focus();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        close.current();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      previous?.focus();
    };
  }, []);

  const id = creating ? null : (chosen ?? latest.data?.id ?? null);
  const showNew = creating || (!chosen && latest.isSuccess && latest.data === null);

  let body;
  if (!chosen && !creating && latest.isPending) {
    body = <Loading label="Loading the conversation" />;
  } else if (!chosen && !creating && latest.isError) {
    body = <LoadError error={latest.error} onRetry={() => void latest.refetch()} />;
  } else if (showNew) {
    body = (
      <div className={styles.newChat}>
        <p className={styles.lead}>
          Ask about your hosts. The Operator reads them with read-only tools and changes nothing.
        </p>
        <NewChat
          onCreated={(newId) => {
            setChosen(newId);
            setCreating(false);
          }}
          onCancel={creating ? () => setCreating(false) : undefined}
        />
      </div>
    );
  } else if (id) {
    body = <ConversationView key={id} id={id} />;
  }

  return (
    <Panel
      as="aside"
      level={2}
      className={`${styles.panel} ${closing ? styles.closing : ""}`}
      aria-labelledby="operator-panel-title"
    >
      <Header
        id={id}
        onClose={onClose}
        onNew={id ? () => setCreating(true) : undefined}
        titleRef={title}
      />
      <div className={styles.body}>{body}</div>
    </Panel>
  );
}
