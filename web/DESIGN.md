# Domovoi web UI: design

The rules for building and changing pages. Read this before touching anything under `web/`.

## Look

A calm operations tool for a homelab owner, used mostly at a desk in the evening.

- **Ground:** warm, slightly tinted dark. Never neutral grey, never black.
- **One folk accent:** a deep embroidery-thread red (`--red`). It marks what needs the owner, the
  current place, the "Now" point and the brand. Primary buttons are warm off-white, not red, so red
  keeps meaning "needs you".
- **States:** muted sage (fine), ochre (warning), dusty blue (info, approvals, running), red
  (critical). A state is always a word plus an icon; colour never stands alone.
- **One typeface,** Golos Text (self-hosted through `@fontsource`), at most four sizes on a page,
  tabular figures for times and counts.
- **Depth, three levels:** the rail is recessed, panels are level 1, what needs the owner is
  level 2 (`Panel level={2}`).
- **Restrained Slavic cross-stitch,** only through the pieces in `src/ui/Stitch.tsx`: the running
  stitch on timelines, the stitched diamond for the current place and the live state, short
  stitched underlines on headings and the page title, four-stitch bands between rail groups, X
  stitches on the edge of rows that need the owner, stitched progress segments, stitched badge
  rings and host tiles, and the square-stitch domovoi mark. Do not add new ornament; the owner
  rejected both heavy folk decoration and a plain look.

## Layout

- A 64px icon rail on the left (groups: Overview, Work, Fleet, Knowledge, Control; Settings at the
  bottom). It opens over the page on hover or keyboard focus and can be pinned open. On phones it
  is a menu.
- A 56px top bar: page title (the only visible page title), search, live state, Operator.
- Content is centred up to `--content-max` (1600px); the top bar shares its edges (`--gutter`).
- Design for 2 to 5 hosts first; check every page at 2, 5 and 30 hosts, and at 1920, 960 and 375px.
  No page may scroll sideways.
- On a phone, the Operator shows the conversation list or one chat, never both.

## Building pages

- Use the kit: `src/ui/kit.tsx` (Button, RowButton for a whole row or tile the page styles
  itself, Tag, StatusText, SectionHeading, Panel, Kbd, Chip, HostName), `src/ui/fields.tsx` (Select, SearchField, Segmented, Checkbox), `src/ui/Collapse.tsx`,
  `src/ui/Stitch.tsx`, `src/ui/Domovoi.tsx`, `src/ui/icons.tsx`, `src/ui/states.tsx`.
- No raw `<button>`, no inline `style`, no native `title`, no raw colours or sizes: every value
  comes from `src/styles/tokens.css`. CSS Modules sit next to their component.
- Machine text the owner may copy (step output, plan hashes, arguments) uses `--font-mono`; all
  other text is Golos Text.
- Every load shows `Loading`, `LoadError` (with retry) or an empty state; inside a panel that
  changes height, give `Loading` a `delay` of 300 so a fast load never flashes it; a failed request never
  reads as an empty list. Use `EmptyState` for a quiet line inside a section and `EmptyPanel` for an
  empty list or page. Error text only comes from `describeError`.
- Every mutation shows its result next to the control. A control that cannot be used gets
  `disabledReason`.
- A state's word, tone and icon live in one place per area (`tone.ts`) and are shared, so a state
  reads the same everywhere.
- Approvals are never given from a list or from chat; lists link to the operation.
- Network access goes only through `src/api/client.ts` (typed from `api/openapi.json`).
- Source files stay at or under 250 lines.

## Motion

Motion explains what changed; it never decorates. Tokens: `--ease-out` to enter, `--ease-in` to
leave (and faster: `--duration-exit`), `--ease-in-out` to move across.

- Pages rise in once (`AppShell`); the rail and top bar stay still. A rail click uses the View
  Transitions API: the old page fades out quickly while the new one fades and rises in. Other links
  keep the plain rise, and browsers without the API fall back to it.
- A segmented control or a tab row slides one highlight pill to the chosen option instead of
  repainting each option; the pill re-measures when the row wraps.
- Lists stagger their first five rows on first appearance only. Filter and tab changes keep the
  current rows (dimmed) until the new ones arrive (`keepPreviousData`), then swap without rising
  again. The page scrollbar's space is always reserved, so nothing shifts.
- Anything that opens inside the page (forms, extra fields) uses `Collapse`, which animates its real
  height both ways, so the content below glides instead of jumping. Its spacing lives inside it.
  While open it also glides when its content changes (one form swapped for another, a view
  switched), so wrap any region whose height changes on a choice in `Collapse open`.
- Content swapped in place (a different step in the same panel) fades in; it does not rise again.
- The operation graph pans 1:1 under a drag with no easing; fit, zoom and follow glide
  (`--duration-slow`). Hovering, focusing or opening a step lights its threads and fades the rest.
- Results of an action rise in; a success check draws itself; a failure shakes briefly; a changed
  state tag pops once.
- The Operator panel slides in (280ms) and out faster (140ms). Dropdown lists grow from their
  control.
- Everything honours `prefers-reduced-motion`: movement becomes an instant change.

## Checks

From `web/`: `npm ci`, `npm run lint`, `npm run typecheck`, `npm test`, `npm run format:check`,
`npm run build`. Run against a dev hub with `cargo run -p domovoi-hub --example dev_hub` and
`npm run dev`.
