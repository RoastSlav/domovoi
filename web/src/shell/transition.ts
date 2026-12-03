/** Navigation wrapped in a view transition, so the old page fades out while the new one rises in. */
import { useLocation, useNavigate } from "react-router";

type ViewTransitionLike = { finished: Promise<void> };
type WithTransitions = Document & {
  startViewTransition?: (update: () => Promise<void>) => ViewTransitionLike;
};

let waiting: (() => void) | null = null;

/** Called by the shell after a navigation has rendered; releases a waiting page transition. */
export function pageRendered() {
  if (!waiting) return;
  // Capture the incoming page at rest; the transition's pseudo elements carry its entrance.
  document.querySelector("[data-page]")?.setAttribute("data-no-enter", "");
  const release = waiting;
  waiting = null;
  release();
}

/** Resolves when the shell reports the next page, or after a short fallback. */
function waitForPage(): Promise<void> {
  waiting?.();
  return new Promise((resolve) => {
    let timer = 0;
    const release = () => {
      window.clearTimeout(timer);
      resolve();
    };
    timer = window.setTimeout(() => {
      if (waiting === release) waiting = null;
      resolve();
    }, 1000);
    waiting = release;
  });
}

/** Navigates to `to`; where the browser supports view transitions the page change is animated. */
export function useTransitionNavigate(): (to: string) => void {
  const navigate = useNavigate();
  const { pathname } = useLocation();
  return (to) => {
    const doc = document as WithTransitions;
    const reduced = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
    if (pathname === to || !doc.startViewTransition || reduced) {
      void navigate(to);
      return;
    }
    // The animation layer takes the pointer from the rail while it runs, which would close a rail
    // the owner is still hovering; hold it open until the page change is over.
    const rail = document.querySelector("nav:hover");
    if (rail) document.documentElement.dataset.railHold = "";
    const transition = doc.startViewTransition(async () => {
      const rendered = waitForPage();
      void navigate(to);
      await rendered;
    });
    void transition.finished.finally(() => delete document.documentElement.dataset.railHold);
  };
}
