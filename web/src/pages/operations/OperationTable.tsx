/** The operation rows: status and what it waits for, the goal, hosts, cycle and last change. */
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { HostName, Panel, Tag } from "../../ui/kit";
import { Time } from "../incidents/Time";
import { operationLook, pauseWords, waitsOnYou } from "./tone";
import styles from "../../ui/listPage.module.css";

type Operation = Schemas["OperationSummaryDto"];

const KIND_WORDS: Record<string, string> = { investigate: "Investigation" };

/** The kind of work in plain words. */
export function kindWord(kind: string): string {
  return KIND_WORDS[kind] ?? kind.charAt(0).toUpperCase() + kind.slice(1).replaceAll("_", " ");
}

/** One quiet line on what the operation is doing or waiting for. */
function waitLine(operation: Operation): string | null {
  if (operation.status === "paused") return pauseWords(operation.pause_reason);
  if (operation.question) return `Asks: ${operation.question.text}`;
  if (operation.resolution) {
    return operation.resolution.verified ? "Fix verified" : "Fix not verified";
  }
  return null;
}

function OperationRow({
  operation,
  hostName,
}: {
  operation: Operation;
  hostName: (id: string) => string;
}) {
  const look = operationLook(operation.status);
  const line = waitLine(operation);
  return (
    <tr
      className={`${styles.row} ${waitsOnYou(operation) ? styles.need : ""}`}
      data-tone={waitsOnYou(operation) ? "red" : look.tone}
    >
      <td className={styles.statusCol}>
        <Tag tone={look.tone} icon={look.icon}>
          {look.label}
        </Tag>
        {line && <span className={styles.waitLine}>{line}</span>}
      </td>
      <td className={styles.what}>
        <Link to={`/operations/${operation.id}`} className={styles.title}>
          {operation.goal}
        </Link>
        <span className={styles.where}>
          {operation.hosts.map((h) => (
            <HostName key={h}>{hostName(h)}</HostName>
          ))}
          <span className={styles.kind}>{kindWord(operation.kind)}</span>
          {operation.incidents[0] && (
            <>
              <span aria-hidden="true">&nbsp;·&nbsp;</span>
              <Link to={`/incidents/${operation.incidents[0]}`} className={styles.incident}>
                Incident
              </Link>
            </>
          )}
        </span>
      </td>
      <td className={styles.num}>
        {operation.cycle + 1}
        <span className="visually-hidden"> cycles</span>
      </td>
      <td className={styles.seen}>
        <Time at={operation.updated_at} />
      </td>
    </tr>
  );
}

/** The operations of one tab in a panel table. */
export function OperationTable({
  items,
  hostName,
}: {
  items: Operation[];
  hostName: (id: string) => string;
}) {
  return (
    <Panel className={styles.tableWrap}>
      <table className={styles.table}>
        <thead>
          <tr>
            <th scope="col">Status</th>
            <th scope="col">Operation</th>
            <th scope="col" className={styles.num}>
              Cycle
            </th>
            <th scope="col">Last change</th>
          </tr>
        </thead>
        <tbody className="stagger">
          {items.map((operation) => (
            <OperationRow key={operation.id} operation={operation} hostName={hostName} />
          ))}
        </tbody>
      </table>
    </Panel>
  );
}
