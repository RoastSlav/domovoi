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
  stitched underlines on headings and the page title, four-stitch bands between rail groups and
  day groups, an X-stitch edge on every list row in its state's thread (red for rows that need the
  owner, linen for quiet ones; `data-tone` on the row), stitched progress segments, stitched badge
  rings and host tiles, the running-stitch track of a `Meter`, small stitched crosses as Markdown
  list markers and the writing caret, and the square-stitch domovoi mark. Do not add new ornament; the owner
  rejected both heavy folk decoration and a plain look.

## Layout

- A 64px icon rail on the left (groups: Overview, Work, Fleet, Knowledge, Control; Settings at the
  bottom). It opens over the page on hover or keyboard focus and can be pinned open. On phones it
  is a menu.
- A 56px top bar: page title (the only visible page title), search, live state, Operator. The
  Operator button toggles the panel (as Ctrl+J does) and reads as pressed while it is open.
- Content is centred up to `--content-max` (1600px); the top bar shares its edges (`--gutter`).
- Design for 2 to 5 hosts first; check every page at 2, 5 and 30 hosts, and at 1920, 960 and 375px.
  No page may scroll sideways.
- On a phone, the Operator shows the conversation list or one chat, never both.

## Building pages

- Use the kit: `src/ui/kit.tsx` (Button, RowButton for a whole row or tile the page styles
  itself, Tag, StatusText, SectionHeading, Panel, Kbd, Chip, HostName), `src/ui/fields.tsx` (Select, SearchField, Segmented, Checkbox, Switch), `src/ui/Collapse.tsx`,
  `src/ui/Stitch.tsx`, `src/ui/Domovoi.tsx`, `src/ui/icons.tsx`, `src/ui/states.tsx`,
  `src/ui/Meter.tsx` (a reading against its warning and critical levels), `src/ui/Hanging.tsx` (a
  confirm hanging from its button), `src/ui/Stepper.tsx` (the steps of a guided flow), `src/ui/PopOnChange.tsx` (a state tag that
  pops once when it changes),
  `src/ui/Modal.tsx` (a dialog for writing at length), `src/ui/hostIcons.ts` (the machine icons
  a host can have), `src/ui/Markdown.tsx` (model and owner text, tables included: never HTML,
  links shown as text), `src/ui/CopyButton.tsx`, `src/ui/ShortId.tsx` (an id as its last eight characters in
  mono, unfolding to the full id with Copy; in the meta line of an incident and an operation) and
  `src/ui/reveal.ts`.
- A reading is shown against the levels that decide when it warns, and links to where those
  levels are set. Machine words (check keys, profile sections) get plain names; the raw key may sit
  beside the name in mono.
- A toolbar gives every control its label above it, so controls share one baseline.
- Buttons: one primary per area (the decision itself, such as Approve or Save); everything else
  is plain. A button that only opens a confirm ("Cancel operation…", "Revoke agent…") is plain;
  the red danger look is for the final destructive button inside that confirm. Fields are 36px
  tall, like buttons, so a field and its buttons line up.
- A confirm for a destructive action hangs from the button that opened it (Escape and a click
  outside close it); it never opens somewhere else on the page.
- An action repeated on every row of a dense list (History, Withdraw…, Remove…) is a small
  button (`size="small"`, `Hanging small`, 28px) with its icon, in a fixed-width actions column so
  the buttons line up from row to row. Decisions that need the owner (Keep this, Make it mine,
  Still true) are regular buttons of one width, in the same column on every item.
- Writing at length (telling Domovoi something) opens a `Modal`: a 65% scrim, the box rising in
  and closing faster, page scroll locked. Escape and the close button close it; a click on the
  scrim does not, because it holds unsaved words. A short confirm still hangs from its button.
  A modal keeps its contents and title until it has faded out (hold what it was opened with;
  start a fresh form on the next opening); emptying it on close leaves a shrunken box fading.
- Every host select shows each host with its machine icon (`pages/hosts/options.ts`:
  `hostOption`, `everyHost` for the fleet), in the closed field and the open list, so a host
  reads the same everywhere. The icon is the owner's choice, set from the host's tile, or the
  hub's guess from what the agent reports.
- A long record grouped by host (what Domovoi knows) is one row per host that opens: its machine
  tile (ochre when some of it is weak), counts and how much is weak; weak hosts first; a search
  opens every row. Each fact says how far it can be trusted with three pips, the source in words
  and when it last held, and keeps its earlier values one click away.
- Tags are chosen from the tags already in use (the most used first, ten then "+N more") and a
  typed tag that matches one in any case takes its spelling, so one idea has one tag. Tags read
  as blue-thread chips; a list row shows three and "+N".
- In a form, a Select takes `layout="form"`: its label sits above it in the same weight as the
  other fields' labels and it fills its column. `inline` is for toolbars and filter rows.
- What opens at the top of a page (a form, the line saying what it just did) sits in one wrapper
  whose gap is taken back, so closed it adds no space and the first heading sits where it does on
  every other page. A tab's actions come before the filters (after them on a phone), so the
  filters never move between tabs.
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
- A package decision (approving an install or uninstall job, a retry, switching a package's
  skills) always asks for the package name typed out and the password
  (`pages/packages/ConfirmFields.tsx`). A job is approved only at the end of the guided install,
  with what exactly is approved (package, signer, hosts, plan) above the decision band.
- Waiting approvals share one raised panel: its header says once that they need the owner, when
  the first window closes and the shared reason; each action is its own bordered card (stitched
  tile and edge in its risk's colour, where it runs, a framed table of what exactly is approved)
  closed by a decision band with what to know or type on the left and Approve and Deny at the
  right end, in the same place on every card. A destructive band is red-tinted.
- Every row with a stitched edge has the same geometry: the thread in a gutter 4 to 12px from the
  panel's edge, the row's text (and its column header) 24px in, so there is a clear 12px between
  thread and text; 16px clear on the right. Group headers inside a list (a host over its
  packages) start at the same 24px.
- A row that opens something (operations of an incident, actions of an operation) is one row
  button: the state's stitched tile, the name and a meta line, a chevron; no underlined text.
- Every chat (the Operator, an incident's Ask) is drawn with `pages/operator/Thread.tsx`: the
  question shows at once, the Operator's ring turns while it works with what it is doing and the
  seconds it has taken, and the answer flows in as Markdown behind a stitched caret.
- The Operator's boxes (the panel and the page's conversation) carry its red cross-stitch seam down
  the left edge, fading at both ends, and its domovoi in a dashed red ring in the header. The
  conversation and its composer share one centred column; the composer sits on a recessed band
  below a dashed seam. Starting a chat uses the same frame, with the choice said again on that
  band beside Start chat.
- A conversation in a list carries a stitched tile of what it is about (the host's own icon, or
  the fleet); the open one's tile is red, and a short fading red thread rides its sliding
  highlight.
- A choice between a few things with something to say about each (a chat's scope) is radio cards:
  tile, name and one line, a tick when chosen; never a bare radio list.
- The operation graph draws links at right angles on their own tracks and never through a step:
  to the next column through the gap, past a column along a channel under the steps, to another
  cycle through the gap between cycles; one line per pair of steps.
- A policy rule is one row on a shared grid under quiet column names: what Domovoi then does (the
  verdict tag, so verdicts read down one column), what it covers, when it applies (one condition a
  line, or Always) and the rule's name, note and state. The column names stay pinned under the
  top bar while a long list scrolls. Rows sit under their host; within a host,
  locked prohibitions come first, then never, asks, on its own. The full sentence is read back in
  the rule's editor. A change that alters what Domovoi may do alone is published through a guided
  flow (changes, findings to acknowledge, replay, password), never in one click. Lists of names
  typed by hand accept commas, spaces or semicolons and save only the clean names.
- A standing state that the page is about (autonomy running or paused, the shadow recorder, the
  audit record unchanged or changed) is a
  strip above or at the top of the content: thread and tag in its state's colour, one sentence,
  its action at the right end.
- An audit entry is one row on a shared grid under pinned column names: when, who (You, You
  in a chat, or Domovoi and its part), what happened as a plain sentence with its area's tag, and
  what it is about (the host and a link to the thing). Rows sit under day headings, newest first;
  the thread's tone comes from the kind's verb, so an unknown `*.failed` still reads red. Four or
  more look-alike entries in a row (same area, same actor) fold into one line that says how many
  and what they were, in the most serious tone among them, and opens to the entries. An entry
  opens in place: its fields in words (host ids as names), then the raw record in mono.
- Filters a list page offers live in the address (a view can be linked); typing searches after
  a short pause, and "Clear filters" keeps its place when hidden so the row never shifts. On a
  phone the selects sit two by two under the search.
- A setting is one row: its name and one line on what it does on the left, its control in a
  fixed column on the right, and a 36px slot at the end for Undo (or Clear, for a saved secret),
  rows parted by dashed hairlines. Every control is the same 36px box at body size, whatever its
  kind: text, number (its unit inside the box), select, list, `Switch` (On or Off with the switch
  at its end; the whole box is the target) and secret (Saved or Not set, with Set or Replace at
  its end; the whole box is the button). No checkboxes and no underlined text actions in a
  settings pane. A changed setting turns ochre. In a narrow card the row stacks: words above a
  full-width control.
- A card one switch turns on carries that switch in its heading, beside its own words. The rest
  of the card folds away while it is off, and a line under the intro says what off means; when
  on, an ochre line names what it still needs before it can work. Switching on and off again is
  no change.
- Content that opens with an animation closes with one: hand `Collapse` its children
  unconditionally (it unmounts them itself once closed), and glide a list's space when rows are
  added or removed.
- Search has two faces. Ctrl K (or Search in the top bar) opens a palette over the current
  page: a field, then the best few results of each kind under its name and count, the group with
  the best result first, and last a row that asks the Operator the text. Before anything is typed
  it offers what was opened from it lately, then places to go. Arrows move one sliding highlight,
  Tab jumps a group, Enter opens, Ctrl Enter (or "See all N results") opens `/search`, which shows
  every result grouped, with the kinds as tabs with counts and a host select, all in the address.
  On `/search` Ctrl K focuses its own field.
- A result reads as on its own page: the thing's stitched tile and thread in its state's tone,
  its name with the matched letters set brighter over a short run of red stitches, one quiet line
  of where and when, the text around a match further down, and its state in that page's words.
  It opens the exact place: an incident, a note, a setting's row (`?field=` rings it), a rule's
  line (`?rule=` rings it).
- The hub ranks everything it stores in one order (`GET /api/v1/search`); the page ranks its own
  catalogue (pages, actions, settings) on the same scale (`pages/search/rank.ts`) and merges the
  two. A word that names a kind ("notes") narrows to that kind but still counts as a word of any
  other thing's name, so "Changing packages" finds the rule called that.
- Network access goes only through `src/api/client.ts` (typed from `api/openapi.json`).
- Source files stay at or under 250 lines.

## Motion

Motion explains what changed; it never decorates. Tokens: `--ease-out` to enter, `--ease-in` to
leave (and faster: `--duration-exit`), `--ease-in-out` to move across.

- Pages rise in once (`AppShell`); the rail and top bar stay still. A rail click uses the View
  Transitions API: the old page fades out first and the new one fades and rises in after it, so
  the two never show at once. Other links
  keep the plain rise, and browsers without the API fall back to it.
- A segmented control or a tab row slides one highlight pill to the chosen option instead of
  repainting each option; the pill re-measures when the row wraps.
- Lists stagger their first five rows on first appearance only. Filter and tab changes keep the
  current rows (dimmed) until the new ones arrive (`keepPreviousData`). The list never goes
  empty in between: the new rows replace the old at once and settle in from the dimmed look
  (never from nothing) with the first-rows stagger, while the box glides from the old height to
  the new (`pages/audit/swap.ts`). "Show older" glides the panel open and its rows settle in the
  same way. The page scrollbar's space is always reserved, so nothing shifts.
- Shared keyframes (`rise-in`, `fade-in`, `draw-in`, `shake`, `pop`) live in `styles/base.css`
  and keep their names inside CSS Modules (`vite.config.ts`); any other keyframe a module needs
  is declared in that module.
- An open row is one band: the highlight covers the row and its detail together, and the detail
  sits inside the band with even spacing, never hanging off the row's bottom edge.
- Anything that opens inside the page (forms, extra fields) uses `Collapse`, which animates its real
  height both ways, so the content below glides instead of jumping. Its spacing lives inside it.
  While open it also glides when its content changes (one form swapped for another, a view
  switched), so wrap any region whose height changes on a choice in `Collapse open`.
- Content swapped in place (a different step in the same panel) fades in; it does not rise again.
- A small mark that comes and goes beside something (an Undo button, an unsaved count) keeps its
  place and fades and scales in and out, so nothing beside it moves. A chip taken out of a field
  shrinks out from its own width, and the chips after it slide over.
- A page whose sub-routes animate their own switch and share state (the Operator's
  conversations, the Settings groups) is one page to the shell (`pageKey` in `AppShell`), so
  switching never remounts it or drops what is unsaved.
- The operation graph pans 1:1 under a drag with no easing; fit, zoom and follow glide
  (`--duration-slow`). Hovering, focusing or opening a step lights its threads and fades the rest.
- A list's current item is marked by one highlight that slides between items (as tabs do).
- A row that changes place (a rule removed into "Removed", put back, re-sorted) slides from its
  old place to its new one (`pages/policy/flip.ts`: mark the list with `useFlip()` and each row
  with `data-flip`); it never teleports. A list waiting on a save dims (`aria-busy`) until it lands.
- Something deleted from a list folds away in place before the page moves on: the row stays,
  as it was when the owner decided, collapsing its height (a `1fr` to `0fr` grid row) while the
  hub changes it and the list reloads; a refused change unfolds it again with the reason on the
  row. A section left empty folds shut the same way. Clip a row only while it folds, so its
  thread and any confirm hanging from it are never cut.
- Opening something near the bottom of the window scrolls with it so its card's bottom stays in
  view (`useRevealOnOpen`).
- Waiting has a voice: a model at work shows what it is doing now and for how long, its reads as
  they happen, and its text flows in behind a stitched caret; a sent question shows at once.
- Results of an action rise in; a success check draws itself; a failure shakes briefly; a changed
  state tag pops once.
- The Operator panel slides in (280ms) and out faster (140ms). Dropdown lists grow from their
  control.
- The search palette, opened many times a day, carries no flourish: it fades and drops 6px into
  place in 150ms and leaves in 90ms. Its results' box glides to each new height instead of
  jumping with every letter; an answer still on its way keeps the last results, dimmed only after
  150ms, and three stitches sew beside the field only after 300ms.
- Everything honours `prefers-reduced-motion`: movement becomes an instant change.

## Checks

From `web/`: `npm ci`, `npm run lint`, `npm run typecheck`, `npm test`, `npm run format:check`,
`npm run build`. Run against a dev hub with `cargo run -p domovoi-hub --example dev_hub` and
`npm run dev`.
