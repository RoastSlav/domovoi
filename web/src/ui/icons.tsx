/** The icon set: one stroke style, drawn on a 24px grid. Icons are only rendered through `Icon`. */
const PATHS = {
  search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4",
  operator:
    "M12 3c.6 4.6 2.4 6.4 7 7-4.6.6-6.4 2.4-7 7-.6-4.6-2.4-6.4-7-7 4.6-.6 6.4-2.4 7-7zM19 16v4M17 18h4",
  approval: "M12 3 4.5 6v5.5c0 4.6 3.1 8 7.5 9.5 4.4-1.5 7.5-4.9 7.5-9.5V6L12 3zM9 12h6M12 9v6",
  alert: "M12 3.5 2.8 20h18.4L12 3.5zM12 10v4.2M12 17.2v.1",
  ok: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM8 12.4l2.7 2.7L16 9.8",
  running: "M12 3a9 9 0 1 1-9 9M12 7.5V12l3 2",
  clock: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7.5V12l3 2",
  key: "M8 11a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM11 12l9-9M17 6l2 2M15 8l2 2",
  hosts:
    "M4.5 4.5h15a1.5 1.5 0 0 1 1.5 1.5v4a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 10V6a1.5 1.5 0 0 1 1.5-1.5zM4.5 13h15a1.5 1.5 0 0 1 1.5 1.5v4a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18.5v-4A1.5 1.5 0 0 1 4.5 13zM7 7.75h.01M7 16.25h.01",
  chevron: "m9 6 6 6-6 6",
  chevronDown: "m6 9 6 6 6-6",
  check: "m5 12.5 4.5 4.5L19 7.5",
  back: "m15 6-6 6 6 6",
  digest:
    "M5.5 5h13A1.5 1.5 0 0 1 20 6.5v12a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 18.5v-12A1.5 1.5 0 0 1 5.5 5zM4 9.5h16M8 3v4M16 3v4M8 13.5h8M8 16.5h5",
  home: "M4 10.5 12 4l8 6.5V19a1 1 0 0 1-1 1h-4.5v-6h-5v6H5a1 1 0 0 1-1-1v-8.5z",
  attention:
    "M4 13.5 6.5 5h11l2.5 8.5V19a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1v-5.5zM4 13.5h4.5l1.5 2.5h4l1.5-2.5H20",
  incidents: "M12 4 3.5 19h17L12 4zM12 10v4M12 16.8v.1",
  operations: "M3 12h4l2.5-6 5 12 2.5-6h4",
  operatorNav: "M12 4c.6 4.4 2.6 6.4 7 7-4.4.6-6.4 2.6-7 7-.6-4.4-2.6-6.4-7-7 4.4-.6 6.4-2.6 7-7z",
  packages: "M12 3.5 19.5 7.5v9L12 20.5l-7.5-4v-9L12 3.5zM4.5 7.5 12 11.5l7.5-4M12 11.5v9",
  knowledge:
    "M5 5.5A1.5 1.5 0 0 1 6.5 4H19v13H6.5A1.5 1.5 0 0 0 5 18.5v-13zM5 18.5A1.5 1.5 0 0 0 6.5 20H19M9 8.5h6",
  policy: "M12 3.5 5 6.5v5c0 4.3 2.9 7.6 7 9 4.1-1.4 7-4.7 7-9v-5l-7-3zM9 12l2.2 2.2L15 10.4",
  audit:
    "M6.5 3.5h11A1.5 1.5 0 0 1 19 5v14a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 5 19V5a1.5 1.5 0 0 1 1.5-1.5zM8.5 8h7M8.5 12h7M8.5 16h4",
  settings:
    "M4 7h9M17 7h3M4 17h3M11 17h9M15 5a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM9 15a2 2 0 1 0 0 4 2 2 0 0 0 0-4z",
  pin: "M9 4h6l-1 5 3 3v2H7v-2l3-3-1-5zM12 14v6",
  hostNas:
    "M5.5 4.5h13a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2v-11a2 2 0 0 1 2-2zM7.5 7.5v7M10.5 7.5v7M13.5 7.5v7M16.5 7.5v7M7.5 17h.01M10 17h.01M14.5 17h2",
  hostServer:
    "M4.5 4h15A1.5 1.5 0 0 1 21 5.5v4a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 9.5v-4A1.5 1.5 0 0 1 4.5 4zM4.5 13h15a1.5 1.5 0 0 1 1.5 1.5v4a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18.5v-4A1.5 1.5 0 0 1 4.5 13zM6.5 7.5h.01M9 7.5h.01M6.5 16.5h.01M9 16.5h.01M13 7.5h4.5M13 16.5h4.5",
  hostBoard:
    "M5.5 4.5h13a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2v-11a2 2 0 0 1 2-2zM6.5 7.5h.01M8.8 7.5h.01M11.1 7.5h.01M13.4 7.5h.01M15.7 7.5h.01M18 7.5h.01M9.3 11h4.4a.8.8 0 0 1 .8.8v3.4a.8.8 0 0 1-.8.8H9.3a.8.8 0 0 1-.8-.8v-3.4a.8.8 0 0 1 .8-.8zM10.5 11V9.8M12.5 11V9.8M10.5 17.2V16M12.5 17.2V16",
  hostContainer: "M4 7.5 12 3.5l8 4v9l-8 4-8-4v-9zM4 7.5l8 4 8-4M12 11.5v9M8 5.5l8 4",
  hostTower:
    "M8.5 3h7A1.5 1.5 0 0 1 17 4.5v15a1.5 1.5 0 0 1-1.5 1.5h-7A1.5 1.5 0 0 1 7 19.5v-15A1.5 1.5 0 0 1 8.5 3zM10 6.5h4M10 9h4M12 16.5h.01",
  hostRack:
    "M4.5 3.5h15A1.5 1.5 0 0 1 21 5v1.5A1.5 1.5 0 0 1 19.5 8h-15A1.5 1.5 0 0 1 3 6.5V5a1.5 1.5 0 0 1 1.5-1.5zM4.5 9.75h15a1.5 1.5 0 0 1 1.5 1.5v1.5a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 12.75v-1.5a1.5 1.5 0 0 1 1.5-1.5zM4.5 16h15a1.5 1.5 0 0 1 1.5 1.5V19a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 19v-1.5A1.5 1.5 0 0 1 4.5 16zM6.5 5.75h.01M6.5 12h.01M6.5 18.25h.01M13 5.75h4.5M13 12h4.5M13 18.25h4.5",
  hostMiniPc:
    "M6 6h12a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2zM7.5 14.5h.01M10 14.5h.01M14.5 14.5h2",
  hostDesktop:
    "M4.5 4h15A1.5 1.5 0 0 1 21 5.5v9a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 14.5v-9A1.5 1.5 0 0 1 4.5 4zM12 16v4M8 20h8",
  hostLaptop:
    "M5.5 5h13A1.5 1.5 0 0 1 20 6.5V16H4V6.5A1.5 1.5 0 0 1 5.5 5zM2.5 16h19l-.8 2.2a1.2 1.2 0 0 1-1.1.8H4.4a1.2 1.2 0 0 1-1.1-.8L2.5 16z",
  hostGpu:
    "M3 7h16.5A1.5 1.5 0 0 1 21 8.5v7a1.5 1.5 0 0 1-1.5 1.5H3M3 5v14M9 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5zM15.5 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5zM6 17v2M10.5 17v2",
  hostVm:
    "M4.5 4h15A1.5 1.5 0 0 1 21 5.5v13a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18.5v-13A1.5 1.5 0 0 1 4.5 4zM3 8h18M6 6h.01M8.5 6h.01M8.5 11h7v5.5h-7z",
  hostCloud: "M7 18.5a4 4 0 0 1-.6-7.95A5.5 5.5 0 0 1 17 9a4.5 4.5 0 0 1 .5 9.5H7z",
  hostRouter:
    "M4.5 13h15a1.5 1.5 0 0 1 1.5 1.5v3a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5v-3A1.5 1.5 0 0 1 4.5 13zM7 13 5.5 5.5M17 13l1.5-7.5M7 16h.01M9.5 16h.01M14 16h3.5",
  hostFirewall:
    "M4.5 5h15v14h-15zM4.5 9.7h15M4.5 14.3h15M9.5 5v4.7M14.5 5v4.7M7 9.7v4.6M12 9.7v4.6M17 9.7v4.6M9.5 14.3V19M14.5 14.3V19",
  hostMedia:
    "M4.5 5h15A1.5 1.5 0 0 1 21 6.5v9a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 15.5v-9A1.5 1.5 0 0 1 4.5 5zM10.5 8.5v5l4-2.5-4-2.5zM8 20h8",
  health:
    "M12 20s-7.5-4.6-7.5-10.2A4.2 4.2 0 0 1 12 7.2a4.2 4.2 0 0 1 7.5 2.6C19.5 15.4 12 20 12 20zM7 12.5h2.6l1.4-2.4 2 4.2 1.4-1.8H17",
  archive:
    "M4.5 4.5h15a1 1 0 0 1 1 1V8a1 1 0 0 1-1 1h-15a1 1 0 0 1-1-1V5.5a1 1 0 0 1 1-1zM5 9v9.5a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V9M10 13h4",
  gauge: "M3.8 16.5a8.2 8.2 0 1 1 16.4 0M12 16.5l3.6-4.6M3.8 16.5h16.4",
  shield: "M12 3.5 5 6.5v5c0 4.3 2.9 7.6 7 9 4.1-1.4 7-4.7 7-9v-5l-7-3zM9 12l2.2 2.2L15 10.4",
  person: "M12 4a3.75 3.75 0 1 0 0 7.5A3.75 3.75 0 0 0 12 4zM5 20c.6-3.9 3.3-6 7-6s6.4 2.1 7 6",
  personCheck:
    "M9.5 4.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7zM3.5 20c.5-3.6 2.9-5.6 6-5.6 1.6 0 2.9.5 3.9 1.4M15 17.5l2 2 4-4.2",
  verified: "M20 12a8 8 0 1 1-2.4-5.7M20.2 3.8v4.6h-4.6M8.8 12.2l2.2 2.2 4.2-4.2",
  leave: "M14 4h4a1.5 1.5 0 0 1 1.5 1.5v13A1.5 1.5 0 0 1 18 20h-4M10 16l-4-4 4-4M6 12h9.5",
  close: "M6 6l12 12M18 6 6 18",
  plus: "M12 5v14M5 12h14",
  menu: "M4 7h16M4 12h16M4 17h16",
  send: "M4 12 20 4l-6 16-3-7-7-1z",
  stop: "M7 7h10v10H7z",
  info: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 11v5.2M12 7.8v.1",
  pause: "M9 6v12M15 6v12",
  play: "M8 5.5v13l10-6.5-10-6.5z",
  zoomIn: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4M8 11h6M11 8v6",
  zoomOut: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4M8 11h6",
  fit: "M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5",
  graph:
    "M6 4.5a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM18 4.5a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM12 15.5a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM7.2 8.3l3.6 7.4M16.8 8.3l-3.6 7.4M8 6.5h8",
  timeline: "M6 4v16M6 7h.01M6 12h.01M6 17h.01M10 7h10M10 12h10M10 17h6",
  plan: "M9 6h11M9 12h11M9 18h11M4.5 5.5l1 1 2-2M4.5 11.5l1 1 2-2M4.5 17.5l1 1 2-2",
  bell: "M6 16v-5a6 6 0 1 1 12 0v5l1.5 2h-15L6 16zM10 20.5a2 2 0 0 0 4 0",
  question:
    "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM9.6 9.4a2.5 2.5 0 1 1 3.4 2.4c-.6.3-1 .8-1 1.5v.4M12 16.8v.1",
  note: "M6 4h9l4 4v12H6V4zM15 4v4h4M9 12h7M9 16h5",
  disk: "M4 6.5C4 5.1 7.6 4 12 4s8 1.1 8 2.5v11c0 1.4-3.6 2.5-8 2.5s-8-1.1-8-2.5v-11zM4 6.5C4 7.9 7.6 9 12 9s8-1.1 8-2.5M4 12c0 1.4 3.6 2.5 8 2.5s8-1.1 8-2.5",
  memory:
    "M3.5 7.5h17v8h-17zM7 10.5v2M11 10.5v2M15 10.5v2M6 15.5V18M10 15.5V18M14 15.5V18M18 15.5V18",
  cpu: "M7 7h10v10H7zM10 10h4v4h-4zM10 3v4M14 3v4M10 17v4M14 17v4M3 10h4M3 14h4M17 10h4M17 14h4",
  thermometer: "M10 4.5a2 2 0 0 1 4 0v9.3a4 4 0 1 1-4 0V4.5zM12 10v6.5",
  battery:
    "M3.5 8h15a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-15a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1zM21.5 11v2M6 11v2M9 11v2",
  plug: "M9 3v5M15 3v5M6.5 8h11v3a5.5 5.5 0 0 1-11 0V8zM12 16.5V21",
  port: "M4 10h16v8H4zM8 14h.01M12 14h.01M16 14h.01M8 10V6h8v4",
  lock: "M6.5 11h11v9h-11zM8.5 11V8a3.5 3.5 0 0 1 7 0v3",
  copy: "M9 9h10v11H9zM5 15V4h10",
  download: "M12 4v11M7.5 10.5 12 15l4.5-4.5M5 19.5h14",
  refresh: "M20 11a8 8 0 0 0-14.3-4.9L4 8M4 4v4h4M4 13a8 8 0 0 0 14.3 4.9L20 16M20 20v-4h-4",
  wrap: "M4 6h16M4 12h13a3 3 0 0 1 0 6h-4M15 16l-2 2 2 2M4 18h5",
  arrowDown: "M12 5v14M6 13l6 6 6-6",
  trash: "M4.5 7h15M9.5 7V4.5h5V7M6.5 7l1 12.5h9l1-12.5M10 11v5M14 11v5",
  undo: "M9 14 4.5 9.5 9 5M4.5 9.5H15a5 5 0 0 1 0 10h-4",
} as const;

/** One icon's path data, for the places that draw an icon outside React (a select's open list). */
export function iconPath(name: IconName): string {
  return PATHS[name];
}

/** Names of the icons the UI can draw. */
export type IconName = keyof typeof PATHS;

type IconProps = {
  /** Which icon. */
  name: IconName;
  /** Rendered size in pixels; the stroke scales with it. */
  size?: number;
  /** Accessible name; omit for decorative icons next to a text label. */
  label?: string;
  className?: string;
  /** Draw the stroke in once, as for a check that confirms something just happened. */
  draw?: boolean;
};

/** Draws one icon from the set in the current text colour. */
export function Icon({ name, size = 16, label, className, draw }: IconProps) {
  return (
    <svg
      className={className}
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={size >= 20 ? 1.8 : 1.6}
      strokeLinecap="round"
      strokeLinejoin="round"
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      focusable="false"
    >
      <path
        d={PATHS[name]}
        pathLength={draw ? 1 : undefined}
        className={draw ? "draw-in" : undefined}
      />
    </svg>
  );
}
