/**
 * A confirm that hangs from the button that opened it: it grows out of the button, nothing else
 * on the page moves, and Escape or a click outside closes it (Escape puts focus back on the
 * button). The card's first field or button takes focus when it opens. It enters and leaves by
 * transitions, so a quick second press reverses it from where it is, and it leaves faster than it
 * came; while leaving it is inert.
 */
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import type { IconName } from "./icons";
import { Button, RowButton } from "./kit";
import { followBottom } from "./reveal";
import styles from "./Hanging.module.css";

/** A little longer than `--duration-exit`, so the card is gone only after it has faded. */
const LEAVE_MS = 180;

/** How long a card keeps following the layout after the window is resized. */
const SETTLE_MS = 600;

/** Room kept between the card and the window's sides. */
const EDGE = 12;

/** The button with its hanging card; `children` gets a `close` to call when done. */
export function Hanging({
  label,
  icon,
  disabledReason,
  danger = false,
  align = "right",
  cardLabel,
  trigger = "plain",
  small = false,
  face,
  wide = false,
  children,
}: {
  /**
   * The opening button's weight: "link" for a quiet action said in passing; "bare" for a
   * button drawn as `face` (a host's tile), named by `label`.
   */
  trigger?: "plain" | "link" | "bare";
  /** A wider card, for a grid of choices rather than a confirm. */
  wide?: boolean;
  /** What a "bare" trigger shows. */
  face?: ReactNode;
  /** A small trigger, for a row of a dense list. */
  small?: boolean;
  label: string;
  icon?: IconName;
  disabledReason?: string;
  /** Red thread for a card whose final button destroys something. */
  danger?: boolean;
  /** Which edge of the button the card lines up with. */
  align?: "left" | "right";
  /** What the card is, for assistive technology, such as "Confirm delete". */
  cardLabel: string;
  children: (close: () => void) => ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const [mounted, setMounted] = useState(false);
  if (open && !mounted) setMounted(true);
  const wrap = useRef<HTMLDivElement>(null);
  const cardId = useId();

  // Closing keeps the card while it fades, then lets it go (unless it was opened again).
  useEffect(() => {
    if (open || !mounted) return undefined;
    const timer = window.setTimeout(() => setMounted(false), LEAVE_MS);
    return () => window.clearTimeout(timer);
  }, [open, mounted]);

  useEffect(() => {
    if (!open) return undefined;
    wrap.current
      ?.querySelector<HTMLElement>(`[data-card] input, [data-card] button`)
      ?.focus({ preventScroll: true });
    const card = wrap.current?.querySelector<HTMLElement>("[data-card]");
    // A card that would run past the window's side moves back inside it; its tie still points at
    // the button. Placed again whenever the window changes size, so a card left open while the
    // window narrows (a phone turned over, a resized window) does not stay where it was.
    const place = () => {
      if (!card || !wrap.current) return;
      card.style.setProperty("--shift", "0px");
      // Its layout box, not its drawn one: it is still scaled down while it enters.
      const left = wrap.current.getBoundingClientRect().left + card.offsetLeft;
      const right = left + card.offsetWidth;
      const over = right - (document.documentElement.clientWidth - EDGE);
      const under = EDGE - left;
      const shift = over > 0 ? -over : under > 0 ? under : 0;
      card.style.setProperty("--shift", `${shift}px`);
    };
    place();
    // Near the bottom of the window, the window follows the card so all of it can be read.
    if (card) followBottom(card, wrap.current?.querySelector("button"));
    // After a resize the page settles over a few frames (rows wrap and ease into place, the card
    // changes its anchor), so the card is placed again on every frame until it has settled.
    let frame = 0;
    let until = 0;
    const follow = () => {
      place();
      if (performance.now() < until) frame = window.requestAnimationFrame(follow);
    };
    const replace = () => {
      until = performance.now() + SETTLE_MS;
      window.cancelAnimationFrame(frame);
      frame = window.requestAnimationFrame(follow);
    };
    window.addEventListener("resize", replace);
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      setOpen(false);
      wrap.current?.querySelector<HTMLButtonElement>("button")?.focus();
    };
    const onDown = (e: PointerEvent) => {
      if (!wrap.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("keydown", onKey);
    document.addEventListener("pointerdown", onDown);
    return () => {
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("pointerdown", onDown);
      window.removeEventListener("resize", replace);
      window.cancelAnimationFrame(frame);
    };
  }, [open]);

  return (
    <div ref={wrap} className={styles.wrap}>
      {trigger === "bare" ? (
        <RowButton
          className={styles.bare}
          aria-label={label}
          aria-expanded={open}
          aria-controls={cardId}
          onClick={() => setOpen(!open)}
          disabledReason={disabledReason}
        >
          {face}
        </RowButton>
      ) : (
        <Button
          variant={trigger}
          size={small ? "small" : "regular"}
          icon={icon}
          aria-expanded={open}
          aria-controls={cardId}
          onClick={() => setOpen(!open)}
          disabledReason={disabledReason}
        >
          {label}
        </Button>
      )}
      {mounted && (
        <div
          id={cardId}
          data-card=""
          data-open={open || undefined}
          inert={!open}
          className={`${styles.card} ${danger ? styles.danger : ""} ${wide ? styles.wide : ""} ${styles[align]}`}
          role="group"
          aria-label={cardLabel}
        >
          {children(() => setOpen(false))}
        </div>
      )}
    </div>
  );
}
