/** The signed-in frame: rail, top bar and the current page, plus the Operator panel. */
import { useQuery } from "@tanstack/react-query";
import { useCallback, useEffect, useState } from "react";
import { Outlet, useNavigate } from "react-router";
import { api, unwrap } from "../api/client";
import { keys } from "../api/events";
import { OperatorPanel } from "../pages/operator/OperatorPanel";
import { Rail } from "./Rail";
import { TopBar } from "./TopBar";
import styles from "./AppShell.module.css";

/** Lays out every signed-in page. */
export function AppShell() {
  const [menuOpen, setMenuOpen] = useState(false);
  const [operatorOpen, setOperatorOpen] = useState(false);
  const navigate = useNavigate();
  const overview = useQuery({
    queryKey: keys.overview,
    queryFn: () => unwrap(api.GET("/api/v1/overview")),
  });

  const openSearch = useCallback(() => navigate("/search"), [navigate]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        openSearch();
      }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "j") {
        event.preventDefault();
        setOperatorOpen((open) => !open);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [openSearch]);

  return (
    <div className={styles.shell}>
      <Rail
        attentionCount={overview.data?.attention_total ?? 0}
        mobileOpen={menuOpen}
        onCloseMobile={() => setMenuOpen(false)}
      />
      <div className={styles.column}>
        <TopBar
          onOpenMenu={() => setMenuOpen(true)}
          onOpenSearch={openSearch}
          onOpenOperator={() => setOperatorOpen(true)}
        />
        <main className={styles.main} id="main">
          <Outlet />
        </main>
      </div>
      {operatorOpen && <OperatorPanel onClose={() => setOperatorOpen(false)} />}
    </div>
  );
}
