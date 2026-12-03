/**
 * A list of short values (addresses, ids, names) as chips with a remove button, and a field that
 * adds on Enter or comma. Names typed by hand may be separated by commas, spaces or semicolons;
 * only the clean, new ones are kept.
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
      {items.map((item) => (
        <span key={item} className={styles.token}>
          <code>{item}</code>
          {!disabled && (
            <RowButton
              className={styles.tokenRemove}
              aria-label={`Remove ${item}`}
              onClick={() => onChange(items.filter((i) => i !== item))}
            >
              <Icon name="close" size={12} />
            </RowButton>
          )}
        </span>
      ))}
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
