/** The right column, shown only when there is context: the attached operation and the host's facts. */
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { SectionHeading, StatusText } from "../../ui/kit";
import { EmptyState, LoadError, Loading } from "../../ui/states";
import { useHost, useOperation } from "./data";
import { hostPresence, operationStatus } from "./tone";
import styles from "./ContextColumn.module.css";

const FACT_LIMIT = 10;

/** Whether a conversation has anything for the right column. */
export function hasContext(conversation: Schemas["ConversationSummaryDto"]): boolean {
  return (
    Boolean(conversation.operation_id) ||
    Boolean(conversation.scope.kind === "host" && conversation.scope.host_name)
  );
}

function AttachedOperation({ id }: { id: string }) {
  const query = useOperation(id);
  return (
    <section aria-labelledby="operator-operation">
      <SectionHeading id="operator-operation">Attached operation</SectionHeading>
      {query.isPending && <Loading label="Loading the operation" />}
      {query.isError && <LoadError error={query.error} onRetry={() => void query.refetch()} />}
      {query.data &&
        (() => {
          const operation = query.data.operation;
          const status = operationStatus(operation.status);
          return (
            <div className={styles.block}>
              <StatusText tone={status.tone} icon={status.icon}>
                {status.word}
              </StatusText>
              <p className={styles.goal}>{operation.goal}</p>
              <Link className={styles.link} to={`/operations/${operation.id}`}>
                Open the operation
              </Link>
            </div>
          );
        })()}
    </section>
  );
}

function HostFacts({ name }: { name: string }) {
  const query = useHost(name);
  return (
    <section aria-labelledby="operator-host">
      <SectionHeading id="operator-host">{name}</SectionHeading>
      {query.isPending && <Loading label="Loading the host" />}
      {query.isError && <LoadError error={query.error} onRetry={() => void query.refetch()} />}
      {query.data &&
        (() => {
          const { host, facts } = query.data;
          const presence = hostPresence(host.connected);
          return (
            <div className={styles.block}>
              <StatusText tone={presence.tone} icon={presence.icon}>
                {presence.word}
              </StatusText>
              {!host.connected && (
                <p className={styles.quiet}>
                  While the host is offline the Operator answers without reading it.
                </p>
              )}
              {facts.length === 0 ? (
                <EmptyState>No facts reported in the last 24 hours.</EmptyState>
              ) : (
                <dl className={styles.facts}>
                  {facts.slice(0, FACT_LIMIT).map((fact) => (
                    <div key={fact.key} className={styles.fact}>
                      <dt>{fact.label}</dt>
                      <dd>
                        {fact.value}
                        {fact.unit ? ` ${fact.unit}` : ""}
                      </dd>
                    </div>
                  ))}
                </dl>
              )}
              <Link className={styles.link} to={`/hosts/${encodeURIComponent(host.name)}`}>
                Open the host
              </Link>
            </div>
          );
        })()}
    </section>
  );
}

/** Context for the conversation: what it is attached to and what the host looks like now. */
export function ContextColumn({
  conversation,
}: {
  conversation: Schemas["ConversationSummaryDto"];
}) {
  const hostName = conversation.scope.kind === "host" ? conversation.scope.host_name : null;
  return (
    <aside className={styles.column} aria-label="Context">
      {conversation.operation_id && <AttachedOperation id={conversation.operation_id} />}
      {hostName && <HostFacts name={hostName} />}
    </aside>
  );
}
