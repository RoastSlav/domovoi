/**
 * The square slot at the end of every setting: Undo while the setting is changed, Clear for a
 * saved secret, else empty. Both buttons stay in place and cross-fade, so one appearing or
 * leaving animates both ways and nothing beside the slot moves.
 */
import { Button } from "../../ui/kit";
import styles from "./Settings.module.css";

/** The slot. Pass `onUndo` while changed; pass `onClear` when the saved value can be cleared. */
export function Slot({ onUndo, onClear }: { onUndo?: () => void; onClear?: () => void }) {
  const showUndo = onUndo !== undefined;
  const showClear = !showUndo && onClear !== undefined;
  return (
    <div className={styles.settingSlot}>
      <span className={styles.slotItem} data-shown={showUndo || undefined} inert={!showUndo}>
        <Button
          icon="undo"
          className={styles.slotButton}
          aria-label="Undo"
          title="Undo"
          onClick={onUndo}
        />
      </span>
      {onClear !== undefined && (
        <span className={styles.slotItem} data-shown={showClear || undefined} inert={!showClear}>
          <Button
            icon="trash"
            className={styles.slotButton}
            aria-label="Clear the saved value"
            title="Clear the saved value"
            onClick={onClear}
          />
        </span>
      )}
    </div>
  );
}
