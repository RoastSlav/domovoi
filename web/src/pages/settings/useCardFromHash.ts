/**
 * Opening Settings at `/settings/<group>#<card>` (as the health strip's "Set it up" does) brings
 * that card into view and draws one ring around it, so the eye lands where the fix is. With
 * `?field=<path>` (as a search result opens it) the ring goes round that one setting, and its
 * control takes the focus.
 */
import { useEffect } from "react";
import { useLocation } from "react-router";

const reduced = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Scrolls to and marks the card named by the address's hash once the cards are drawn. */
export function useCardFromHash(ready: boolean) {
  const { hash, key, search } = useLocation();
  useEffect(() => {
    if (!ready || hash.length < 2) return;
    const card = document.querySelector(
      `[aria-labelledby="settings-${CSS.escape(decodeURIComponent(hash.slice(1)))}"]`,
    );
    if (!(card instanceof HTMLElement)) return;
    const path = new URLSearchParams(search).get("field");
    const row = path ? card.querySelector(`[data-path="${CSS.escape(path)}"]`) : null;
    const target = row instanceof HTMLElement ? row : card;
    target.scrollIntoView({
      behavior: reduced() ? "instant" : "smooth",
      block: row ? "center" : "start",
    });
    if (row)
      row
        .querySelector<HTMLElement>("input, select, textarea, button")
        ?.focus({ preventScroll: true });
    // A ring that fades out over a second and a half; a fade alone when motion is reduced.
    target.animate?.(
      [
        { boxShadow: "0 0 0 2px var(--ochre)" },
        { boxShadow: "0 0 0 2px var(--ochre)", offset: 0.4 },
        { boxShadow: "0 0 0 2px transparent" },
      ],
      { duration: reduced() ? 600 : 1600, easing: "ease-out" },
    );
  }, [ready, hash, key, search]);
}
