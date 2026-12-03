/**
 * A check's warning and critical levels on one scale, redrawn as they are edited, with the latest
 * reading on it, so a level can be set by seeing where the host is now.
 */
import { Meter, type Zone } from "../../ui/Meter";
import type { CheckInfo } from "./checkCatalog";
import { num, numberSetting, readingTone, type Values } from "./checkSettings";
import styles from "./Checks.module.css";

/** The scale of `info` for `values`. */
export function LevelScale({
  info,
  values,
  reading,
}: {
  info: CheckInfo;
  values: Values;
  reading: number | null;
}) {
  const scale = info.scale!;
  const top = scale.top;
  const unit = numberSetting(info, scale.warning)?.unit.split(" ")[0] ?? "";
  const w = typeof values[scale.warning] === "number" ? (values[scale.warning] as number) : null;
  const c =
    scale.critical && typeof values[scale.critical] === "number"
      ? (values[scale.critical] as number)
      : null;
  const zones: Zone[] = [];
  if (scale.falls) {
    // Lower is worse: the critical stretch starts at 0.
    if (!scale.critical && w !== null) zones.push({ from: 0, to: w / top, tone: "red" });
    if (c !== null) zones.push({ from: 0, to: c / top, tone: "red" });
    if (scale.critical && w !== null)
      zones.push({ from: (c ?? 0) / top, to: w / top, tone: "ochre" });
  } else {
    if (w !== null) zones.push({ from: w / top, to: (c ?? top) / top, tone: "ochre" });
    if (c !== null) zones.push({ from: c / top, to: 1, tone: "red" });
  }
  const tone = reading === null ? "soft" : readingTone(reading, scale, values);
  const parts = [
    reading !== null ? `Now ${num(Number(reading.toFixed(1)))} ${unit}` : "No reading yet",
    w !== null
      ? `${scale.critical ? "warns" : "critical"} ${scale.falls ? "below" : "at"} ${num(w)} ${unit}`
      : null,
    c !== null ? `critical ${scale.falls ? "below" : "at"} ${num(c)} ${unit}` : null,
  ].filter(Boolean);
  return (
    <div className={styles.scale}>
      <Meter
        fill={reading === null ? null : reading / top}
        tone={tone}
        zones={zones}
        label={parts.join(", ")}
      />
      <div className={styles.scaleLegend} aria-hidden="true">
        <span>0</span>
        <span>{parts.join(" · ")}</span>
        <span>
          {num(top)} {unit}
        </span>
      </div>
    </div>
  );
}
