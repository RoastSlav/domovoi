/**
 * A reading on a scale: the track is a running stitch, the warning and critical stretches are
 * tinted in their colours, and the reading is a solid thread in its state's tone ending in a small
 * knot. Ticks mark the levels. It is a `meter` for assistive technology, read out by `label`.
 */
import type { Tone } from "./Stitch";
import styles from "./Meter.module.css";

/** A stretch of the scale, from 0 to 1, tinted in a tone. */
export type Zone = { from: number; to: number; tone: Tone };

const clamp = (n: number) => Math.min(1, Math.max(0, n));

/** Draws a reading. `fill` and the zones run from 0 (left) to 1 (right). */
export function Meter({
  fill,
  tone,
  zones = [],
  label,
}: {
  /** The reading's place on the scale, 0 to 1, or null when there is no reading. */
  fill: number | null;
  tone: Tone;
  zones?: readonly Zone[];
  /** What the meter says, such as "68 % free; warns below 15 %". */
  label: string;
}) {
  const at = fill === null ? null : clamp(fill) * 100;
  const ticks = [...new Set(zones.flatMap((z) => [z.from, z.to]))].filter((t) => t > 0 && t < 1);
  return (
    <span
      className={`${styles.meter} ${styles[tone]}`}
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={at === null ? undefined : Math.round(at)}
      aria-valuetext={label}
    >
      <svg viewBox="0 0 100 10" preserveAspectRatio="none" aria-hidden="true" focusable="false">
        {zones.map((z) => (
          <rect
            key={`${z.from}-${z.to}`}
            className={styles[`zone_${z.tone}`]}
            x={clamp(z.from) * 100}
            y={0}
            width={Math.max(0, clamp(z.to) - clamp(z.from)) * 100}
            height={10}
          />
        ))}
        {ticks.map((t) => (
          <rect key={t} className={styles.tick} x={t * 100 - 0.25} y={0} width={0.5} height={10} />
        ))}
        {at !== null && <rect className={styles.fill} x={0} y={3} width={at} height={4} />}
      </svg>
    </span>
  );
}
