/**
 * A list of short values (addresses, ids, names) as chips with a remove button, and a field that
 * adds on Enter or comma. Names typed by hand may be separated by commas, spaces or semicolons;
 * only the clean, new ones are kept. A chip taken away (removed, or by Undo) shrinks out in place
 * so the ones after it slide over rather than jump.
 */
import { useState, type KeyboardEvent } from "react";
import { Icon } from "../../ui/icons";
import { RowButton } from "../../ui/kit";
import styles from "./Settings.module.css";

/** The field. */
export function TokenField({
  id,
  items,
  placeholder,
  disabled,
  onChange,
}: {
  id: string;
  items: readonly string[];
  placeholder?: string;
  disabled?: boolean;
  onChange: (items: string[]) => void;
}) {
  const [typed, setTyped] = useState("");
  // The items last seen, the order chips are drawn in, and the chips still shrinking out.
  const [seen, setSeen] = useState<readonly string[]>(items);
  const [drawn, setDrawn] = useState<readonly string[]>(items);
  const [leaving, setLeaving] = useState<readonly string[]>([]);
  if (seen !== items && seen.join("\n") !== items.join("\n")) {
    const gone = seen.filter((d) => !items.includes(d));
    setSeen(items);
    const out = [...leaving.filter((l) => !items.includes(l)), ...gone];
    // A chip added again goes to the end, like any new one.
    const kept = drawn.filter((d) => out.includes(d) || (items.includes(d) && seen.includes(d)));
    setLeaving(out);
    setDrawn([...kept, ...items.filter((i) => !kept.includes(i))]);
  }
  const shown = drawn.filter((d) => items.includes(d) || leaving.includes(d));
  const add = () => {
    const names = typed
      .split(/[,;\s]+/)
      .map((s) => s.trim())
      .filter((s, i, all) => s && !items.includes(s) && all.indexOf(s) === i);
    if (names.length) onChange([...items, ...names]);
    setTyped("");
  };
  const keyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter" || e.key === ",") {
      e.preventDefault();
      add();
    } else if (e.key === "Backspace" && typed === "" && items.length) {
      onChange(items.slice(0, -1));
    }
  };
  return (
    <div className={styles.tokens} data-disabled={disabled || undefined}>
      {shown.map((item) => {
        const out = leaving.includes(item) && !items.includes(item);
        return (
          <span
            key={item}
            className={styles.token}
            data-leaving={out || undefined}
            aria-hidden={out || undefined}
            onAnimationEnd={
              out ? () => setLeaving((now) => now.filter((l) => l !== item)) : undefined
            }
          >
            <code>{item}</code>
            {!disabled && (
              <RowButton
                className={styles.tokenRemove}
                aria-label={`Remove ${item}`}
                tabIndex={out ? -1 : undefined}
                onClick={() => onChange(items.filter((i) => i !== item))}
              >
                <Icon name="close" size={12} />
              </RowButton>
            )}
          </span>
        );
      })}
      {!disabled && (
        <input
          id={id}
          value={typed}
          placeholder={items.length ? "Add another" : (placeholder ?? "Type and press Enter")}
          onChange={(e) => setTyped(e.target.value)}
          onKeyDown={keyDown}
          onBlur={add}
        />
      )}
    </div>
  );
}
