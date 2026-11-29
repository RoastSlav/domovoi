/** The side rail: icons only, opening over the page on hover or focus, or pinned open. */
import { useEffect, useState, type MouseEvent } from "react";
import { NavLink } from "react-router";
import { DomovoiMark } from "../ui/Domovoi";
import { Icon } from "../ui/icons";
import { StitchBand, StitchRhombus } from "../ui/Stitch";
import { NAV_GROUPS, SETTINGS_ITEM, type NavItem } from "./nav";
import { useTransitionNavigate } from "./transition";
import styles from "./Rail.module.css";

const PIN_KEY = "domovoi.rail.pinned";

/** A plain click goes through the page transition; modified clicks keep the browser's behaviour. */
function navClick(
  event: MouseEvent<HTMLAnchorElement>,
  to: string,
  go: (to: string) => void,
  onNavigate?: () => void,
) {
  onNavigate?.();
  if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) {
    return;
  }
  event.preventDefault();
  go(to);
}

function readPinned(): boolean {
  try {
    return localStorage.getItem(PIN_KEY) === "1";
  } catch {
    return false;
  }
}

function Item({
  item,
  badge,
  onNavigate,
}: {
  item: NavItem;
  badge?: number;
  onNavigate?: () => void;
}) {
  const go = useTransitionNavigate();
  return (
    <li>
      <NavLink
        to={item.to}
        end={item.to === "/"}
        className={styles.item}
        onClick={(event) => navClick(event, item.to, go, onNavigate)}
      >
        {({ isActive }) => (
          <>
            {isActive && <StitchRhombus className={styles.current} />}
            <Icon name={item.icon} size={20} />
            <span className={styles.label}>{item.label}</span>
            {badge ? (
              <span className={styles.badge} aria-label={`${badge} need you`}>
                {badge}
              </span>
            ) : null}
          </>
        )}
      </NavLink>
    </li>
  );
}

type RailProps = {
  /** How many items wait on the owner; shown on Attention. */
  attentionCount: number;
  /** On narrow screens the rail is a menu the top bar opens. */
  mobileOpen: boolean;
  onCloseMobile: () => void;
};

/** The app's main navigation. */
export function Rail({ attentionCount, mobileOpen, onCloseMobile }: RailProps) {
  const [pinned, setPinned] = useState(readPinned);
  const go = useTransitionNavigate();

  useEffect(() => {
    try {
      localStorage.setItem(PIN_KEY, pinned ? "1" : "0");
    } catch {
      // Storage may be unavailable; the pin then lasts for this page only.
    }
    document.documentElement.dataset.railPinned = pinned ? "true" : "false";
  }, [pinned]);

  const classes = [styles.rail, pinned && styles.pinned, mobileOpen && styles.mobileOpen]
    .filter(Boolean)
    .join(" ");

  return (
    <nav className={classes} aria-label="Main">
      <NavLink
        to="/"
        className={styles.brand}
        onClick={(event) => navClick(event, "/", go, onCloseMobile)}
      >
        <DomovoiMark size={26} label="Domovoi" />
        <span className={styles.label}>Domovoi</span>
      </NavLink>
      {NAV_GROUPS.map((group) => (
        <div key={group.label} className={styles.group}>
          <div className={styles.groupLabel}>
            <StitchBand className={styles.groupBand} />
            <span className={styles.label}>{group.label}</span>
          </div>
          <ul>
            {group.items.map((item) => (
              <Item
                key={item.to}
                item={item}
                badge={item.to === "/attention" ? attentionCount : undefined}
                onNavigate={onCloseMobile}
              />
            ))}
          </ul>
        </div>
      ))}
      <div className={styles.foot}>
        <button
          type="button"
          className={styles.pin}
          aria-pressed={pinned}
          onClick={() => setPinned((p) => !p)}
        >
          <Icon name="pin" />
          <span className={styles.label}>{pinned ? "Let it close" : "Keep open"}</span>
        </button>
        <ul>
          <Item item={SETTINGS_ITEM} onNavigate={onCloseMobile} />
        </ul>
      </div>
    </nav>
  );
}
