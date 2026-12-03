/** The signed-in frame: rail, top bar and the current page, plus the Operator panel. */
import { useQuery } from "@tanstack/react-query";
import { useCallback, useEffect, useLayoutEffect, useState } from "react";
import { Outlet, useLocation } from "react-router";
import { api, unwrap } from "../api/client";
import { keys } from "../api/events";
import { OperatorPanel } from "../pages/operator/OperatorPanel";
import { Palette } from "../pages/search/Palette";
import { Rail } from "./Rail";
import { TopBar } from "./TopBar";
import { pageRendered } from "./transition";
import styles from "./AppShell.module.css";

/** Lays out every signed-in page. */
export function AppShell() {
  const [menuOpen, setMenuOpen] = useState(false);
  const [operator, setOperator] = useState<"closed" | "open" | "closing">("closed");
  const [searching, setSearching] = useState(false);
  const { pathname } = useLocation();
  // The Operator and Settings animate their own switches (a conversation, a group) and keep state
  // across them (Settings holds unsaved changes for every group), so their routes are one page.
  const pageKey = pathname.startsWith("/operator")
    ? "/operator"
    : pathname.startsWith("/settings")
      ? "/settings"
      : pathname;
  const overview = useQuery({
    queryKey: keys.overview,
    queryFn: () => unwrap(api.GET("/api/v1/overview")),
  });

  useEffect(() => {
    if (operator !== "closing") return;
    const timer = window.setTimeout(() => setOperator("closed"), 140);
    return () => window.clearTimeout(timer);
  }, [operator]);

  // On the search page its own field takes the shortcut; everywhere else the palette opens.
  const openSearch = useCallback(() => {
    if (pathname === "/search") {
      document.querySelector<HTMLInputElement>("[data-search-field] input")?.focus();
    } else {
      setSearching(true);
    }
  }, [pathname]);

  // Releases a rail click's view transition once the new page has committed (see transition.ts).
  useLayoutEffect(() => pageRendered(), [pathname]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        if (searching) setSearching(false);
        else openSearch();
      }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "j") {
        event.preventDefault();
        setOperator((state) => (state === "open" ? "closing" : "open"));
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [openSearch, searching]);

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
          onToggleOperator={() => setOperator((state) => (state === "open" ? "closing" : "open"))}
          operatorOpen={operator === "open"}
        />
        <main className={styles.main} id="main">
          {/* Keyed by path so each page arrives with the same short rise; the shell stays still. */}
          <div key={pageKey} className={styles.page} data-page>
            <Outlet />
          </div>
        </main>
      </div>
      <Palette open={searching} onClose={() => setSearching(false)} />
      {operator !== "closed" && (
        <OperatorPanel closing={operator === "closing"} onClose={() => setOperator("closing")} />
      )}
    </div>
  );
}
