/**
 * Opening Settings at `/settings/<group>#<card>` (as the health strip's "Set it up" does) brings
 * that card into view and draws one ring around it, so the eye lands where the fix is.
 */
import { useEffect } from "react";
import { useLocation } from "react-router";

const reduced = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Scrolls to and marks the card named by the address's hash once the cards are drawn. */
export function useCardFromHash(ready: boolean) {
  const { hash, key } = useLocation();
  useEffect(() => {
    if (!ready || hash.length < 2) return;
    const card = document.querySelector(
      `[aria-labelledby="settings-${CSS.escape(decodeURIComponent(hash.slice(1)))}"]`,
    );
    if (!(card instanceof HTMLElement)) return;
    card.scrollIntoView({ behavior: reduced() ? "instant" : "smooth", block: "start" });
    // A ring that fades out over a second and a half; a fade alone when motion is reduced.
    card.animate?.(
      [
        { boxShadow: "0 0 0 2px var(--ochre)" },
        { boxShadow: "0 0 0 2px var(--ochre)", offset: 0.4 },
        { boxShadow: "0 0 0 2px transparent" },
      ],
      { duration: reduced() ? 600 : 1600, easing: "ease-out" },
    );
  }, [ready, hash, key]);
}
