/**
 * A dialog over the page, for a form too big to open in place. It is the platform's modal
 * `<dialog>`: focus stays inside, Escape closes it and the page behind is dimmed and inert. A
 * click on the dimmed page does not close it, because what is typed inside would be lost. It
 * rises in and leaves faster than it came.
 */
import { useEffect, useId, useRef, type ReactNode } from "react";
import { Button } from "./kit";
import styles from "./Modal.module.css";

/** The dialog. `title` names it; `note` says in one line what it is for. */
export function Modal({
  open,
  onClose,
  title,
  note,
  children,
}: {
  open: boolean;
  onClose: () => void;
  title: string;
  note?: string;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (open && !dialog.open) {
      if (typeof dialog.showModal === "function") dialog.showModal();
      else dialog.setAttribute("open", "");
    } else if (!open && dialog.open) {
      if (typeof dialog.close === "function") dialog.close();
      else dialog.removeAttribute("open");
    }
  }, [open]);

  return (
    <dialog
      ref={ref}
      className={styles.dialog}
      aria-labelledby={`${id}-title`}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      <div className={styles.box}>
        <header className={styles.head}>
          <div>
            <h2 id={`${id}-title`} className={styles.title}>
              {title}
            </h2>
            {note && <p className={styles.note}>{note}</p>}
          </div>
          <Button variant="link" icon="close" aria-label="Close" onClick={onClose} />
        </header>
        {children}
      </div>
    </dialog>
  );
}
