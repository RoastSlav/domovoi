/** Home's "Needs you": the few most urgent things, newest first, each opening where it is handled. */
import { Link } from "react-router";
import { SectionHeading } from "../../ui/kit";
import { AttentionRow, RowList } from "../attention/AttentionRow";
import { newestFirst, type AttentionItem } from "../attention/items";
import styles from "./HomePage.module.css";

const MAX = 5;

/** Not rendered when nothing needs the owner; the status sentence says so instead. */
export function NeedsYou({ items, now }: { items: readonly AttentionItem[]; now: number }) {
  if (items.length === 0) {
    return null;
  }
  // `items` is most urgent first: keep the most urgent few, then show those newest first.
  const shown = newestFirst(items.slice(0, MAX));
  const more = items.length - shown.length;
  return (
    <section aria-labelledby="needs-title">
      <SectionHeading id="needs-title" note={`${items.length} open · newest first`}>
        Needs you
      </SectionHeading>
      <RowList level={2} label="Needs you">
        {shown.map((item) => (
          <AttentionRow key={item.key} item={item} now={now} />
        ))}
      </RowList>
      {more > 0 && (
        <p className={styles.more}>
          <Link to="/attention">And {more} more →</Link>
        </p>
      )}
    </section>
  );
}
