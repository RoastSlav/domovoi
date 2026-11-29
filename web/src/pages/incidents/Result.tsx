/** The outcome line under a control: what happened, or why it did not, in plain words. */
import { Icon } from "../../ui/icons";
import { describeError } from "../../ui/states";
import styles from "./Actions.module.css";

type Outcome = { isSuccess: boolean; isError: boolean; error: unknown };

/** Shows the success text after a mutation lands, or its error through `describeError`. */
export function Result({ of, success }: { of: Outcome; success: string }) {
  if (of.isError) {
    return (
      <p className={`${styles.result} ${styles.bad}`} role="alert">
        <Icon name="alert" />
        {describeError(of.error)}
      </p>
    );
  }
  if (of.isSuccess) {
    return (
      <p className={`${styles.result} ${styles.good}`} role="status">
        <Icon name="ok" draw />
        {success}
      </p>
    );
  }
  return null;
}
