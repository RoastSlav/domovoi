/** The one sentence that says whether the owner is needed, and how fresh it is. */
import { Link } from "react-router";
import { ago, countWord } from "../attention/format";
import styles from "./HomePage.module.css";

type Props = {
  /** Things that need the owner now. */
  needs: number;
  /** Less urgent items that wait on the Attention page. */
  elsewhere: number;
  /** Other facts worth one quiet line ("1 operation running"); empty when the house is quiet. */
  others: string[];
  /** When the data last answered, ms since the epoch. */
  updatedAt: number;
  now: number;
};

/** "Two things need you." with its quiet line and the freshness of the data. */
export function StatusLine({ needs, elsewhere, others, updatedAt, now }: Props) {
  const sentence =
    needs === 0
      ? elsewhere > 0
        ? "Nothing urgent needs you."
        : "Nothing needs you."
      : `${countWord(needs)} ${needs === 1 ? "thing needs" : "things need"} you.`;
  const quiet =
    others.length === 0
      ? needs === 0
        ? "The house is quiet."
        : "The house is otherwise quiet."
      : `${others.join(" · ")}.`;
  const updated = updatedAt > 0 ? new Date(updatedAt).toISOString() : undefined;
  return (
    <div className={styles.status}>
      <div>
        <h1 className={styles.sentence}>{sentence}</h1>
        <p className={styles.quiet}>
          {quiet}
          {elsewhere > 0 && (
            <>
              {" "}
              <Link to="/attention" className={styles.quietLink}>
                {elsewhere === 1 ? "1 item" : `${elsewhere} items`} on Attention →
              </Link>
            </>
          )}
        </p>
      </div>
      {updated && (
        <span className={styles.updated}>
          <b aria-hidden="true" />
          Updated <time dateTime={updated}>{ago(updated, now)}</time>
        </span>
      )}
    </div>
  );
}
