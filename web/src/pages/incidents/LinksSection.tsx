/**
 * How this incident is linked to others: the cause it follows, the cause triage proposed for
 * the owner to confirm, and the incidents that follow it. A link is undone with Not related.
 */
import { useState } from "react";
import { Link } from "react-router";
import { Collapse } from "../../ui/Collapse";
import type { Schemas } from "../../api/client";
import { Button, Panel } from "../../ui/kit";
import { useIncidentCommands } from "./queries";
import { Result } from "./Result";
import styles from "./IncidentPage.module.css";
import form from "./Actions.module.css";

type Links = Schemas["IncidentLinksDto"];

function To({ incident }: { incident: Schemas["LinkedIncidentDto"] }) {
  return <Link to={`/incidents/${incident.id}`}>{incident.title}</Link>;
}

/** The links panel, or nothing when the incident is linked to no other. */
export function LinksSection({
  id,
  links,
  resolved,
}: {
  id: string;
  links: Links;
  resolved: boolean;
}) {
  const { confirmLink, unlink } = useIncidentCommands(id);
  const [asking, setAsking] = useState(false);
  const { follows, proposed, affected } = links;
  const linked = Boolean(follows || proposed) || affected.length > 0;
  // After the last link is undone the panel stays to say so, then closes with the next visit.
  const said = confirmLink.isSuccess || unlink.isSuccess || confirmLink.isError || unlink.isError;
  if (!linked && !said) {
    return null;
  }
  const busy = confirmLink.isPending || unlink.isPending ? "Saving…" : undefined;
  const notRelated = () => {
    if (follows && links.by_relation) {
      setAsking(true);
    } else {
      unlink.mutate(false);
    }
  };

  return (
    <Panel level={2} as="section" className={styles.links} aria-labelledby="links-title">
      <h2 id="links-title" className={styles.panelTitle}>
        Linked incidents
      </h2>
      {follows && (
        <p className={styles.linkPart}>
          Follows <To incident={follows} />. It stays quiet while its cause speaks for both, and
          speaks up again if it still fails after the cause resolves.
        </p>
      )}
      <Collapse open={Boolean(proposed)}>
        {proposed && (
          <div className={styles.linkPart}>
            <p>
              Probably caused by <To incident={proposed.incident} />. {proposed.why}
            </p>
            {proposed.relation && (
              <p className={styles.soft}>Confirming also remembers that {proposed.relation}.</p>
            )}
          </div>
        )}
      </Collapse>
      {affected.length > 0 && (
        <div className={styles.linkPart}>
          <p>Also affected, and quiet while this one is open:</p>
          <ul>
            {affected.map((child) => (
              <li key={child.id}>
                <To incident={child} />
              </li>
            ))}
          </ul>
        </div>
      )}
      {!resolved && (proposed || follows) && (
        <div className={`${form.row} ${styles.linkPart}`}>
          {proposed && (
            <Button
              variant="primary"
              icon="ok"
              onClick={() => confirmLink.mutate()}
              disabledReason={busy}
            >
              Confirm cause
            </Button>
          )}
          <Button onClick={notRelated} aria-expanded={asking} disabledReason={busy}>
            Not related
          </Button>
        </div>
      )}
      <Collapse open={asking}>
        <div className={styles.linkPart}>
          <div className={form.form} role="group" aria-label="Undo the link">
            <p>
              Your relation linked these two. Remove it too, so it links nothing again? If you keep
              it, these two are still not linked again until this incident resolves.
            </p>
            <div className={form.formActions}>
              <Button
                variant="danger"
                onClick={() => {
                  setAsking(false);
                  unlink.mutate(true);
                }}
              >
                Unlink and remove the relation
              </Button>
              <Button
                onClick={() => {
                  setAsking(false);
                  unlink.mutate(false);
                }}
              >
                Unlink only
              </Button>
              <Button variant="link" onClick={() => setAsking(false)}>
                Cancel
              </Button>
            </div>
          </div>
        </div>
      </Collapse>
      <div aria-live="polite">
        <Result of={confirmLink} success="It now follows its cause." />
        <Result of={unlink} success="Unlinked: it is its own problem again." />
      </div>
    </Panel>
  );
}
