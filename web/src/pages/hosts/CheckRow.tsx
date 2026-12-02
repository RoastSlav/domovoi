/**
 * One check as a row: what it watches in plain words, whether it runs and how often, its levels in
 * a sentence, the latest reading, and who set it. Edit opens its editor in place.
 */
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Button, StatusText } from "../../ui/kit";
import type { CheckInfo } from "./checkCatalog";
import { CheckEditor } from "./CheckEditor";
import { effective, everyWords, levelsSentence, num } from "./checkSettings";
import styles from "./Checks.module.css";

type Check = Schemas["HostCheckDto"];
type Settings = Schemas["CheckSettingsDto"];

/** A check row with its editor. */
export function CheckRow({
  info,
  check,
  reading,
  open,
  drawn,
  mounts,
  services,
  pending,
  onToggle,
  onSave,
}: {
  info: CheckInfo;
  check: Check | undefined;
  reading: { value: number; unit: string } | null;
  open: boolean;
  /** Whether the editor is drawn: while open, and while it closes. */
  drawn: boolean;
  mounts: readonly string[];
  services: readonly string[];
  pending: boolean;
  onToggle: () => void;
  onSave: (settings: Settings | null) => void;
}) {
  const now = effective(info, check);
  const levels = levelsSentence(info, now.values);
  return (
    <li id={`check-${info.key}`} className={styles.check} data-open={open || undefined}>
      <div className={styles.checkRow}>
        <div className={styles.checkText}>
          <span className={styles.checkTitle}>
            <b>{info.title}</b>
            <code>{info.key}</code>
          </span>
          <span className={styles.watches}>{info.watches}</span>
          <span className={styles.checkNow}>
            <StatusText tone={now.enabled ? "sage" : "soft"} icon={now.enabled ? "ok" : "close"}>
              {now.enabled ? "On" : "Off"}
            </StatusText>
            {now.enabled && <span>{everyWords(now.interval)}</span>}
            {now.enabled && levels && <span>{levels}</span>}
            {reading && (
              <span className={styles.nowValue}>
                now {num(Number(reading.value.toFixed(1)))} {reading.unit}
              </span>
            )}
          </span>
        </div>
        <div className={styles.checkSide}>
          {check?.overrides ? (
            <span className={styles.badge}>Your settings</span>
          ) : (
            <span className={styles.badgeQuiet}>Agent's settings</span>
          )}
          <Button
            variant="link"
            aria-expanded={open}
            aria-label={`${open ? "Close" : "Edit"} ${info.title}`}
            onClick={onToggle}
          >
            {open ? "Close" : "Edit"}
          </Button>
        </div>
      </div>
      <Collapse open={open}>
        {drawn && (
          <CheckEditor
            key={open ? "open" : "closing"}
            info={info}
            check={check}
            reading={reading?.value ?? null}
            mounts={mounts}
            services={services}
            pending={pending}
            onSave={onSave}
            onCancel={onToggle}
          />
        )}
      </Collapse>
    </li>
  );
}
