/**
 * The left list of settings groups: a stitched tile, the name and what is in it. One highlight
 * slides to the open group, with a short red thread riding it (as the Operator's list does). A
 * group with unsaved changes carries an ochre stitch and one with problems a red one, each with
 * words for assistive technology.
 */
import { Link } from "react-router";
import { Icon } from "../../ui/icons";
import { StitchedTile } from "../../ui/Stitch";
import { useSlidingIndicator } from "../../ui/useSlidingIndicator";
import type { GroupSpec } from "./spec";
import styles from "./Settings.module.css";

/** What the list says beside a group. */
export type GroupMarks = { unsaved: number; problems: boolean };

/** The list. `selected` is null on a phone's list view. */
export function GroupNav({
  groups,
  selected,
  marks,
}: {
  groups: readonly GroupSpec[];
  selected: string | null;
  marks: ReadonlyMap<string, GroupMarks>;
}) {
  const track = useSlidingIndicator<HTMLUListElement>('[aria-current="page"]', selected);
  return (
    <nav aria-label="Settings groups" className={styles.nav}>
      <ul ref={track} className={styles.navTrack}>
        {groups.map((g) => {
          const mark = marks.get(g.id);
          const current = g.id === selected;
          return (
            <li key={g.id}>
              <Link
                to={`/settings/${g.id}`}
                className={styles.navItem}
                aria-current={current ? "page" : undefined}
              >
                <StitchedTile
                  tone={mark?.problems || current ? "red" : "soft"}
                  label={mark?.problems ? "Has problems" : current ? "Open" : "Group"}
                >
                  <Icon name={g.icon} />
                </StitchedTile>
                <span className={styles.navText}>
                  <span className={styles.navTitle}>{g.title}</span>
                  <small>{g.blurb}</small>
                </span>
                {mark && mark.unsaved > 0 && (
                  <span className={styles.navMark} data-tone="ochre">
                    <span aria-hidden="true">{mark.unsaved}</span>
                    <span className="visually-hidden">
                      {mark.unsaved === 1
                        ? "one unsaved change"
                        : `${mark.unsaved} unsaved changes`}
                    </span>
                  </span>
                )}
              </Link>
            </li>
          );
        })}
      </ul>
    </nav>
  );
}
