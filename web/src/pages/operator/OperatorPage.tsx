/** The Operator page: conversations on the left, the open one in the centre, context on the right. */
import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { Icon } from "../../ui/icons";
import { DomovoiMark } from "../../ui/Domovoi";
import { Button, Panel } from "../../ui/kit";
import { ContextColumn, hasContext } from "./ContextColumn";
import { ConversationList } from "./ConversationList";
import { ConversationPane } from "./ConversationPane";
import { useConversation } from "./data";
import { NewChat } from "./NewChat";
import styles from "./OperatorPage.module.css";

/** What the Operator can do, shown when no conversation is open. */
function Intro({ onNew }: { onNew: () => void }) {
  return (
    <div className={styles.intro}>
      <DomovoiMark size={44} />
      <p className={styles.introLead}>
        Ask about your hosts. The Operator reads them with read-only tools and changes nothing.
      </p>
      <p className={styles.introNote}>
        Pick a conversation on the left, or start a new one. Each chat is about all hosts or one
        host, chosen at the start.
      </p>
      <Button variant="primary" icon="operator" onClick={onNew}>
        New chat
      </Button>
    </div>
  );
}

function Context({ id }: { id: string }) {
  const query = useConversation(id);
  if (!query.data || !hasContext(query.data)) {
    return null;
  }
  return (
    <Panel className={styles.context}>
      <ContextColumn conversation={query.data} />
    </Panel>
  );
}

/** `/operator` and `/operator/:id`. */
export function OperatorPage() {
  const { id } = useParams();
  const navigate = useNavigate();
  const [creating, setCreating] = useState(false);

  const created = (newId: string) => {
    setCreating(false);
    navigate(`/operator/${newId}`);
  };

  let centre;
  if (creating) {
    centre = <NewChat onCreated={created} onCancel={() => setCreating(false)} />;
  } else if (id) {
    centre = <ConversationPane key={id} id={id} onDeleted={() => navigate("/operator")} />;
  } else {
    centre = <Intro onNew={() => setCreating(true)} />;
  }

  return (
    <div className={styles.page}>
      <h1 className="visually-hidden">Operator</h1>
      {/* On a phone only one of the list and the chat shows; the route decides which. */}
      <div className={styles.layout} data-view={id || creating ? "chat" : "list"}>
        <Panel as="section" className={styles.side} aria-labelledby="operator-list">
          <div className={styles.sideHeader}>
            <h2 id="operator-list">Conversations</h2>
            <Button
              icon="operator"
              onClick={() => setCreating(true)}
              disabledReason={creating ? "Choose a scope on the right." : undefined}
            >
              New chat
            </Button>
          </div>
          <div className={styles.sideList}>
            <ConversationList currentId={id} />
          </div>
        </Panel>
        <Panel as="section" className={styles.centre} aria-label="Conversation">
          <Link className={styles.back} to="/operator" onClick={() => setCreating(false)}>
            <Icon name="back" />
            Conversations
          </Link>
          {centre}
        </Panel>
        {id && !creating && <Context id={id} />}
      </div>
    </div>
  );
}
