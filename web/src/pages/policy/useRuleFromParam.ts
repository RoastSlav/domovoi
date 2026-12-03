/**
 * Opening Policy at `/policy?rule=<id>` (as a search result does) brings that rule's line into
 * view and draws one ring around it that fades, so the eye lands on the rule that was found.
 */
import { useEffect } from "react";
import { useSearchParams } from "react-router";

const reduced = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Scrolls to and rings the rule named by `?rule=` once the rules are drawn. */
export function useRuleFromParam(ready: boolean) {
  const [params] = useSearchParams();
  const rule = params.get("rule");
  useEffect(() => {
    if (!ready || !rule) return;
    const line = document.querySelector(`[data-flip="${CSS.escape(rule)}"]`);
    if (!(line instanceof HTMLElement)) return;
    line.scrollIntoView({ behavior: reduced() ? "instant" : "smooth", block: "center" });
    line.animate?.(
      [
        { boxShadow: "inset 0 0 0 2px var(--ochre)" },
        { boxShadow: "inset 0 0 0 2px var(--ochre)", offset: 0.4 },
        { boxShadow: "inset 0 0 0 2px transparent" },
      ],
      { duration: reduced() ? 600 : 1600, easing: "ease-out" },
    );
  }, [ready, rule]);
}
