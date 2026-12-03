/** The Operator page: conversations on the left, the open one in the centre, context on the right. */
import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { Icon } from "../../ui/icons";
import { SearchField } from "../../ui/fields";
import { Button, Panel } from "../../ui/kit";
import { ConversationList } from "./ConversationList";
import { ConversationPane } from "./ConversationPane";
import { Intro } from "./Intro";
import { NewChat } from "./NewChat";
import styles from "./OperatorPage.module.css";

/** `/operator` and `/operator/:id`. */
export function OperatorPage() {
  const { id } = useParams();
  const navigate = useNavigate();
  const [creating, setCreating] = useState(false);
  const [q, setQ] = useState("");

  const created = (newId: string) => {
    setCreating(false);
    navigate(`/operator/${newId}`);
  };

  let centre;
  if (creating) {
    centre = <NewChat onCreated={created} onCancel={() => setCreating(false)} />;
  } else if (id) {
    centre = <ConversationPane id={id} onDeleted={() => navigate("/operator")} />;
  } else {
    centre = (
      <Intro onNew={() => setCreating(true)} onOpen={(newId) => navigate(`/operator/${newId}`)} />
    );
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
          <div className={styles.sideFilter}>
            <SearchField
              label="Find a conversation"
              placeholder="Find a conversation"
              value={q}
              onChange={setQ}
            />
          </div>
          <div className={styles.sideList}>
            <ConversationList currentId={id} q={q} />
          </div>
        </Panel>
        <Panel as="section" className={styles.centre} aria-label="Conversation">
          <Link className={styles.back} to="/operator" onClick={() => setCreating(false)}>
            <Icon name="back" />
            Conversations
          </Link>
          {/* The intro, a new chat and a conversation fade into each other. Between conversations the
              view stays mounted: the old one dims while the next loads, then the next settles in. */}
          <div key={creating ? "new" : id ? "chat" : "intro"} className={styles.centreBody}>
            {centre}
          </div>
        </Panel>
      </div>
    </div>
  );
}
