/** The slim bar above every page: page title, search, live state and the Operator. */
import { useLocation } from "react-router";
import { useLiveState } from "../api/events";
import { Icon } from "../ui/icons";
import { Button, Kbd } from "../ui/kit";
import { ALL_ITEMS } from "./nav";
import styles from "./TopBar.module.css";

const LIVE_LABEL = {
  connecting: "Connecting",
  live: "Live",
  reconnecting: "Reconnecting",
} as const;

type TopBarProps = {
  onOpenMenu: () => void;
  onOpenSearch: () => void;
  onOpenOperator: () => void;
};

/** Shows where the owner is and the tools that work from every page. */
export function TopBar({ onOpenMenu, onOpenSearch, onOpenOperator }: TopBarProps) {
  const { pathname } = useLocation();
  const live = useLiveState();
  const current =
    ALL_ITEMS.find((item) => item.to !== "/" && pathname.startsWith(item.to)) ??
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
        <span>Search</span>
        <Kbd>Ctrl K</Kbd>
      </button>
      <span className={`${styles.live} ${styles[live]}`} role="status">
        <b aria-hidden="true" />
        {LIVE_LABEL[live]}
      </span>
      <Button icon="operator" onClick={onOpenOperator}>
        Operator
      </Button>
    </header>
  );
}
