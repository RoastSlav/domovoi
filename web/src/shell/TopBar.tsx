/** The slim bar above every page: page title, search, live state and the Operator. */
import { useLocation } from "react-router";
import { useLiveState } from "../api/events";
import { DomovoiMark } from "../ui/Domovoi";
import { Icon } from "../ui/icons";
import { StitchRhombus } from "../ui/Stitch";
import { Button, Kbd } from "../ui/kit";
import { ALL_ITEMS, SEARCH_ITEM } from "./nav";
import styles from "./TopBar.module.css";

const LIVE_LABEL = {
  connecting: "Connecting",
  live: "Live",
  reconnecting: "Reconnecting",
} as const;

type TopBarProps = {
  onOpenMenu: () => void;
  onOpenSearch: () => void;
  /** Opens the Operator panel, or closes it when it is open. */
  onToggleOperator: () => void;
  /** Whether the Operator panel is open, so the button can say so. */
  operatorOpen: boolean;
};

/** Shows where the owner is and the tools that work from every page. */
export function TopBar({ onOpenMenu, onOpenSearch, onToggleOperator, operatorOpen }: TopBarProps) {
  const { pathname } = useLocation();
  const live = useLiveState();
  const current =
    [...ALL_ITEMS, SEARCH_ITEM].find((item) => item.to !== "/" && pathname.startsWith(item.to)) ??
    ALL_ITEMS.find((item) => item.to === "/");

  return (
    <header className={styles.bar}>
      <button type="button" className={styles.menu} onClick={onOpenMenu} aria-label="Open the menu">
        <Icon name="menu" size={20} />
      </button>
      <div className={styles.title}>
        {current && <Icon name={current.icon} size={18} />}
        <p className={styles.name}>{current?.label ?? "Domovoi"}</p>
      </div>
      <button type="button" className={styles.search} onClick={onOpenSearch}>
        <Icon name="search" />
        <span className={styles.searchWord}>Search</span>
        <Kbd>Ctrl K</Kbd>
      </button>
      <span className={`${styles.live} ${styles[live]}`} role="status">
        <StitchRhombus className={styles.liveMark} size={10} />
        <span className={styles.liveWord}>{LIVE_LABEL[live]}</span>
      </span>
      <Button
        onClick={onToggleOperator}
        className={styles.operator}
        aria-label="Operator"
        aria-expanded={operatorOpen}
        aria-keyshortcuts="Control+J"
      >
        <DomovoiMark size={13} />
        <span className={styles.operatorWord}>Operator</span>
      </Button>
    </header>
  );
}
