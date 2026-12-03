/** The embroidery pieces: the only places red-thread stitching appears in the UI. */
import styles from "./Stitch.module.css";

/** A short band of four cross stitches (red, linen, linen, red) that separates groups. */
export function StitchBand({ className }: { className?: string }) {
  const threads = ["red", "linen", "linen", "red"] as const;
  return (
    <svg
      className={className ?? styles.band}
      width="28"
      height="6"
      viewBox="0 0 28 6"
      aria-hidden="true"
      focusable="false"
    >
      {threads.map((thread, i) => {
        const x = 1.2 + i * 7;
        return (
          <g key={i} className={styles[thread]} strokeWidth="1.1" strokeLinecap="round">
            <path className={styles.under} d={`M${x} 4.8 ${x + 3.6} 1.2`} />
            <path className={styles.over} d={`M${x} 1.2 ${x + 3.6} 4.8`} />
          </g>
        );
      })}
    </svg>
  );
}

/**
 * The stitched rhombus that marks the current place: the classic embroidery diamond with its centre
 * stitch, on a 5 by 5 grid so it reads as a diamond at any size. It takes the current text colour.
 */
export function StitchRhombus({ className, size = 10 }: { className?: string; size?: number }) {
  return (
    <svg
      className={className}
      width={size}
      height={size}
      viewBox="0 0 5 5"
      shapeRendering="crispEdges"
      aria-hidden="true"
      focusable="false"
    >
      <path
        d="M2 0h1v1H2zM1 1h1v1H1zM3 1h1v1H3zM0 2h1v1H0zM2 2h1v1H2zM4 2h1v1H4zM1 3h1v1H1zM3 3h1v1H3zM2 4h1v1H2z"
        fill="currentColor"
      />
    </svg>
  );
}

/** Progress drawn as stitched segments: done segments are a run of fine cross stitches. */
export function StitchProgress({
  done,
  total,
  label,
}: {
  done: number;
  total: number;
  label: string;
}) {
  return (
    <div className={styles.progress} role="img" aria-label={label}>
      {Array.from({ length: total }, (_, i) => (
        <i key={i} className={i < done ? styles.on : undefined} />
      ))}
    </div>
  );
}

/** The thread colour of a state, used by stitched outlines. */
export type Tone = "sage" | "ochre" | "red" | "blue" | "soft";

/** A rounded square whose border is a running stitch in the state's colour. */
export function StitchedTile({
  tone,
  children,
  label,
}: {
  tone: Tone;
  children: React.ReactNode;
  label: string;
}) {
  return (
    <span className={`${styles.tile} ${styles[tone]}`} role="img" aria-label={label}>
      <svg className={styles.tileRing} viewBox="0 0 36 36" aria-hidden="true" focusable="false">
        <rect
          x=".75"
          y=".75"
          width="34.5"
          height="34.5"
          rx="8.25"
          pathLength="126"
          fill="none"
          strokeWidth="1.5"
          strokeLinecap="round"
          strokeDasharray="6 3"
        />
      </svg>
      {children}
    </span>
  );
}

/** A round badge with a stitched ring, used for timeline events. */
export function StitchedBadge({
  tone,
  children,
  label,
  size = "small",
}: {
  tone: Tone;
  children: React.ReactNode;
  label: string;
  /** small: timeline events; large: the Now badge. */
  size?: "small" | "large";
}) {
  return (
    <span
      className={`${styles.badge} ${styles[size]} ${styles[tone]}`}
      role="img"
      aria-label={label}
    >
      {children}
    </span>
  );
}

/** Three cross stitches sewn one after another: the Operator is still writing. */
export function StitchWriting({ label = "Writing" }: { label?: string }) {
  return (
    <span className={styles.writing} role="status" aria-label={label}>
      {[0, 1, 2].map((i) => (
        <svg key={i} width="8" height="8" viewBox="0 0 8 8" aria-hidden="true" focusable="false">
          <path d="M1.5 6.5 6.5 1.5" />
          <path d="M1.5 1.5 6.5 6.5" />
        </svg>
      ))}
    </span>
  );
}
