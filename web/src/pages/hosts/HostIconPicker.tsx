/**
 * The host's machine icon, which opens a card to choose another: Automatic (the hub's guess from
 * what the agent reports), then every icon. A choice saves at once and is as easily changed back,
 * so nothing asks to confirm it.
 */
import type { Schemas } from "../../api/client";
import { Hanging } from "../../ui/Hanging";
import { HOST_ICONS, hostIconInfo } from "../../ui/hostIcons";
import { Icon } from "../../ui/icons";
import { RowButton } from "../../ui/kit";
import { StitchedTile, type Tone } from "../../ui/Stitch";
import { Result } from "../incidents/Result";
import { useHostCommands } from "./queries";
import styles from "./HostIconPicker.module.css";

/** The tile and its picker. `tone` and `status` are the tile's, as the header draws it. */
export function HostIconPicker({
  host,
  tone,
  status,
}: {
  host: Schemas["HostDto"];
  tone: Tone;
  status: string;
}) {
  const { setIcon } = useHostCommands(host.name);
  const current = hostIconInfo(host.icon);
  const choice = host.icon_choice ?? null;
  return (
    <div className={styles.picker}>
      <Hanging
        trigger="bare"
        align="left"
        wide
        label={`${host.name}: ${status}. Machine icon: ${current.label}. Change it`}
        cardLabel="Choose the machine icon"
        face={
          <StitchedTile tone={tone} label={`${host.name}: ${status}`}>
            <Icon name={current.icon} size={20} />
          </StitchedTile>
        }
      >
        {(close) => (
          <div className={styles.card}>
            <p className={styles.title}>Machine icon</p>
            <div className={styles.grid} role="group" aria-label="Icons">
              <RowButton
                className={`${styles.choice} ${styles.auto}`}
                aria-pressed={choice === null}
                onClick={() => setIcon.mutate(null, { onSuccess: close })}
                disabledReason={setIcon.isPending ? "Saving…" : undefined}
              >
                <Icon name="refresh" size={20} />
                <span>Automatic</span>
              </RowButton>
              {HOST_ICONS.map((i) => (
                <RowButton
                  key={i.id}
                  className={styles.choice}
                  aria-pressed={choice === i.id}
                  onClick={() => setIcon.mutate(i.id, { onSuccess: close })}
                  disabledReason={setIcon.isPending ? "Saving…" : undefined}
                >
                  <Icon name={i.icon} size={20} />
                  <span>{i.label}</span>
                </RowButton>
              ))}
            </div>
            <p className={styles.note}>
              Automatic picks from what the agent reports: its system, chip and battery.
            </p>
            <Result
              of={{ isSuccess: false, isError: setIcon.isError, error: setIcon.error }}
              success=""
            />
          </div>
        )}
      </Hanging>
    </div>
  );
}
