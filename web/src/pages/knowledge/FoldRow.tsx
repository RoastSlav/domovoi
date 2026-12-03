/**
 * A list row that can fold away in place (see `leaving.ts`), with the reason under it when a
 * change to it was refused: the error sits by the row's own control, not at the panel's foot.
 */
import type { ReactNode } from "react";
import { Result } from "../incidents/Result";
import styles from "./Knowledge.module.css";

/** Only a failure, as a line under the row; success is the row folding away or changing. */
export function RowError({ of }: { of: { isError: boolean; error: unknown } }) {
  return <Result of={{ isSuccess: false, isError: of.isError, error: of.error }} success="" />;
}

/** The row: `leaving` folds it to nothing; `tone` threads its stitched edge. */
export function FoldRow({
  leaving,
  tone,
  className,
  error,
  below,
  children,
}: {
  leaving: boolean;
  tone: string;
  className?: string;
  error?: { isError: boolean; error: unknown };
  /** What opens under the row (a fact's history), folding away with it. */
  below?: ReactNode;
  children: ReactNode;
}) {
  return (
    <li className={styles.foldRow} data-leaving={leaving || undefined}>
      <div className={styles.fold}>
        <div className={`${styles.line} ${className ?? ""}`} data-tone={tone}>
          {children}
        </div>
        {below}
        {error && (
          <div className={styles.rowError}>
            <RowError of={error} />
          </div>
        )}
      </div>
    </li>
  );
}
