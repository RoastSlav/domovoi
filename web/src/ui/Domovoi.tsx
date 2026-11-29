/** The brand mark: a small domovoi worked in cross-stitch on a 13 by 13 grid. */
const THREAD =
  "M4 0h5v1H4zM2 1h9v1H2zM1 2h11v1H1zM1 3h11v1H1zM0 4h2v1H0zM11 4h2v1H11zM0 5h1v1H0zM12 5h1v1H12zM0 6h1v1H0zM6 6h1v1H6zM12 6h1v1H12zM0 7h2v1H0zM3 7h7v1H3zM11 7h2v1H11zM0 8h3v1H0zM4 8h1v1H4zM6 8h1v1H6zM8 8h1v1H8zM10 8h3v1H10zM1 9h2v1H1zM4 9h1v1H4zM6 9h1v1H6zM8 9h1v1H8zM10 9h2v1H10zM2 10h1v1H2zM4 10h1v1H4zM6 10h1v1H6zM8 10h1v1H8zM10 10h1v1H10zM3 11h2v1H3zM6 11h1v1H6zM8 11h2v1H8zM2 12h2v1H2zM9 12h2v1H9z";
const BEARD =
  "M3 8h1v1H3zM5 8h1v1H5zM7 8h1v1H7zM9 8h1v1H9zM3 9h1v1H3zM5 9h1v1H5zM7 9h1v1H7zM9 9h1v1H9zM3 10h1v1H3zM5 10h1v1H5zM7 10h1v1H7zM9 10h1v1H9zM5 11h1v1H5zM7 11h1v1H7z";
const EYES = "M3 5h1v1H3zM9 5h1v1H9z";

/** Draws the domovoi mark at the given pixel size (a multiple of 13 keeps stitches crisp). */
export function DomovoiMark({ size = 26, label }: { size?: number; label?: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 13 13"
      shapeRendering="crispEdges"
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      focusable="false"
    >
      <path d={THREAD} fill="var(--red)" />
      <path d={BEARD} fill="var(--red-deep)" />
      <path d={EYES} fill="var(--text)" />
    </svg>
  );
}
