/** The search page's results: one panel per kind, best kind first, each row sewn in its state's
 * thread like the rows of the thing's own page. */
import { Link } from "react-router";
import { Icon } from "../../ui/icons";
import { HitBody } from "./HitRow";
import { KIND_LABEL, type Hit, type Kind } from "./hits";
import { rememberOpened, type Group } from "./queries";
import styles from "./SearchPage.module.css";

/** A list of results that open their page, each remembered as recently opened. */
export function HitList({ hits, label }: { hits: readonly Hit[]; label: string }) {
  return (
    <ul className={styles.rows} aria-label={label}>
      {hits.map((hit) => (
        <li key={hit.key} className={styles.item}>
          {hit.to && (
            <Link
              to={hit.to}
              className={styles.row}
              data-tone={hit.tone}
              onClick={() => rememberOpened(hit)}
            >
              <HitBody hit={hit} />
            </Link>
          )}
        </li>
      ))}
    </ul>
  );
}

/**
 * Every group under its heading. With one kind chosen its group shows in full; otherwise each
 * shows its best few and a link to the rest.
 */
export function ResultGroups({
  groups,
  kind,
  showKind,
}: {
  groups: readonly Group[];
  kind: Kind | null;
  showKind: (kind: Kind) => string;
}) {
  return (
    <div className={styles.groups}>
      {groups.map((group) => {
        const id = `search-group-${group.kind}`;
        const more = group.total - group.hits.length;
        return (
          <section key={group.kind} className={styles.group} aria-labelledby={id}>
            <h2 id={id} className={styles.groupHead}>
              {KIND_LABEL[group.kind]}
              <span className={styles.count}>{group.total}</span>
            </h2>
            <div className={styles.panel}>
              <HitList hits={group.hits} label={KIND_LABEL[group.kind]} />
              {more > 0 &&
                (kind ? (
                  <p className={styles.cap}>
                    The best {group.hits.length} of {group.total}. More words narrow it down.
                  </p>
                ) : (
                  <Link to={showKind(group.kind)} replace className={styles.showAll}>
                    Show all {group.total} {KIND_LABEL[group.kind].toLowerCase()}
                    <Icon name="chevron" size={14} />
                  </Link>
                ))}
            </div>
          </section>
        );
      })}
    </div>
  );
}
