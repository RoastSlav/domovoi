/** One list row: kind, host and title with a meta line, and one button that navigates. */
import type { ReactNode } from "react";
import { useNavigate } from "react-router";
import { Icon } from "../../ui/icons";
import { Button } from "../../ui/kit";
import type { Look } from "./tone";
import styles from "./Row.module.css";

type RowProps = {
  /** The row's kind, shown in its first column. */
  kind: Look;
  /** Marks a row that waits for the owner with the red cross-stitch edge. */
  need?: boolean;
  host: string | null;
  title: string;
  /** The quiet line under the title. */
  meta: ReactNode;
  /** The one button. It only navigates. */
  action: { label: string; to: string; primary?: boolean };
  /** A taller row for a progress line. */
  tall?: boolean;
};

/** A row of Needs you, Work in progress or the Attention page. */
export function Row({ kind, need, host, title, meta, action, tall }: RowProps) {
  const navigate = useNavigate();
  return (
    <li className={`${styles.row} ${need ? styles.need : ""} ${tall ? styles.tall : ""}`}>
      <span className={`${styles.kind} ${styles[kind.tone]}`}>
        <Icon name={kind.icon} />
        {kind.label}
      </span>
      <div className={styles.body}>
        <p className={styles.title}>
          {host && <em>{host}</em>}
          {title}
        </p>
        <div className={styles.meta}>{meta}</div>
      </div>
      <Button
        className={styles.action}
        variant={action.primary ? "primary" : "plain"}
        onClick={() => navigate(action.to)}
        aria-label={`${action.label}: ${host ? `${host}, ` : ""}${title}`}
      >
        {action.label}
      </Button>
    </li>
  );
}
