/**
 * A confirm that hangs from the button that opened it: it grows out of the button, nothing else
 * on the page moves, and Escape or a click outside closes it (Escape puts focus back on the
 * button). The card's first field or button takes focus when it opens.
 */
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import type { IconName } from "./icons";
import { Button } from "./kit";
import styles from "./Hanging.module.css";

/** The button with its hanging card; `children` gets a `close` to call when done. */
export function Hanging({
  label,
  icon,
  disabledReason,
  danger = false,
  align = "right",
  cardLabel,
  children,
}: {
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
  const wrap = useRef<HTMLDivElement>(null);
  const cardId = useId();

  useEffect(() => {
    if (!open) return undefined;
    wrap.current
      ?.querySelector<HTMLElement>(`[data-card] input, [data-card] button`)
      ?.focus({ preventScroll: true });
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
    };
  }, [open]);

  return (
    <div ref={wrap} className={styles.wrap}>
      <Button
        icon={icon}
        aria-expanded={open}
        aria-controls={cardId}
        onClick={() => setOpen(!open)}
        disabledReason={disabledReason}
      >
        {label}
      </Button>
      {open && (
        <div
          id={cardId}
          data-card=""
          className={`${styles.card} ${danger ? styles.danger : ""} ${styles[align]}`}
          role="group"
          aria-label={cardLabel}
        >
          {children(() => setOpen(false))}
        </div>
      )}
    </div>
  );
}
