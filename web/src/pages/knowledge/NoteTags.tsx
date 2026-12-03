/**
 * A note's tags as small chips with a stitch of thread before each, the same in the notes list,
 * on a note's page and in the editor's suggestions. A list row shows the first few and says how
 * many more there are, so a note with many tags keeps its row one line high.
 */
import styles from "./Tags.module.css";

/** The tags; `max` keeps only the first few, with "+N" for the rest (named for screen readers). */
export function NoteTags({ tags, max }: { tags: readonly string[]; max?: number }) {
  if (tags.length === 0) return null;
  const shown = max !== undefined && tags.length > max ? tags.slice(0, max) : tags;
  const rest = tags.slice(shown.length);
  return (
    <ul className={styles.noteTags} aria-label="Tags">
      {shown.map((t) => (
        <li key={t} className={styles.noteTag}>
          {t}
        </li>
      ))}
      {rest.length > 0 && (
        <li className={styles.more} aria-label={`and ${rest.join(", ")}`}>
          +{rest.length}
        </li>
      )}
    </ul>
  );
}
