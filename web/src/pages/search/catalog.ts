/**
 * What the search finds without asking the hub: every setting (opening Settings at its row),
 * the pages of the rail, and a few actions. The hub searches records; these are the places and
 * doings of the app itself.
 */
import { ALL_ITEMS } from "../../shell/nav";
import type { IconName } from "../../ui/icons";
import { GROUPS } from "../settings/groups";

/** A thing the page finds on its own. */
export type LocalItem = {
  kind: "setting" | "page" | "action";
  id: string;
  title: string;
  /** The second line: where it lives or what it does. */
  detail: string;
  /** Other words it is found by. */
  keys: string;
  /** Longer words it is found by, never shown. */
  body?: string;
  icon: IconName;
  /** Where it goes; an action with `ask` asks the Operator instead. */
  to?: string;
  ask?: boolean;
};

/** Words a person may use for a page, beyond its name. */
const PAGE_WORDS: Record<string, string> = {
  "/": "overview dashboard start",
  "/attention": "needs me waiting approvals inbox",
  "/incidents": "alerts problems",
  "/operations": "investigations fixes runs",
  "/operator": "chat ask conversations assistant",
  "/hosts": "machines servers fleet",
  "/packages": "skills install store jobs",
  "/knowledge": "facts notes runbooks past work",
  "/policy": "rules autonomy permissions shadow",
  "/audit": "log history who did what record",
  "/settings": "configuration preferences options",
};

const PAGES: LocalItem[] = ALL_ITEMS.map((item) => ({
  kind: "page",
  id: item.to,
  title: item.label,
  detail: "Page",
  keys: PAGE_WORDS[item.to] ?? "",
  icon: item.icon,
  to: item.to,
}));

const ACTIONS: LocalItem[] = [
  {
    kind: "action",
    id: "add-host",
    title: "Add host",
    detail: "Enroll a machine, step by step",
    keys: "new host enroll agent machine server",
    icon: "plus",
    to: "/hosts/new",
  },
  {
    kind: "action",
    id: "pause-autonomy",
    title: "Pause autonomy",
    detail: "Make Domovoi ask you before everything",
    keys: "stop acting alone autonomy policy halt",
    icon: "pause",
    to: "/policy",
  },
  {
    kind: "action",
    id: "new-note",
    title: "Write a note",
    detail: "A runbook or anything Domovoi should know",
    keys: "new note runbook knowledge",
    icon: "note",
    to: "/knowledge/notes/new",
  },
  {
    kind: "action",
    id: "new-chat",
    title: "New Operator chat",
    detail: "Ask about your hosts",
    keys: "chat operator conversation question",
    icon: "operator",
    to: "/operator",
  },
  {
    kind: "action",
    id: "import-package",
    title: "Import a package",
    detail: "Add a signed package to the store",
    keys: "upload package skills store",
    icon: "packages",
    to: "/packages",
  },
  {
    kind: "action",
    id: "publish-policy",
    title: "Publish the policy draft",
    detail: "Review changes, findings and replay",
    keys: "policy draft publish rules",
    icon: "policy",
    to: "/policy/publish",
  },
];

const SETTINGS: LocalItem[] = GROUPS.flatMap((group) =>
  group.sections.flatMap((section) =>
    section.fields.map((field) => ({
      kind: "setting" as const,
      id: field.path,
      title: field.label,
      detail: `${group.title} · ${section.title}`,
      keys: `${section.title} ${field.path.replace(/[._]/g, " ")}`,
      body: `${field.help ?? ""} ${section.intro ?? ""} ${group.blurb}`,
      icon: group.icon,
      to: `/settings/${group.id}?field=${encodeURIComponent(field.path)}#${section.id}`,
    })),
  ),
);

/** Everything the page searches itself. */
/** Sections drawn by their own editor (retention, updates) rather than plain fields. */
const SECTIONS: LocalItem[] = GROUPS.flatMap((group) =>
  group.sections
    .filter((section) => section.extra)
    .map((section) => ({
      kind: "setting" as const,
      id: `${group.id}#${section.id}`,
      title: section.title,
      detail: group.title,
      keys: `${section.id} ${section.extra ?? ""}`,
      body: `${section.intro ?? ""} ${group.blurb}`,
      icon: group.icon,
      to: `/settings/${group.id}#${section.id}`,
    })),
);

export const LOCAL_ITEMS: readonly LocalItem[] = [...ACTIONS, ...PAGES, ...SETTINGS, ...SECTIONS];

/** The pages and actions offered before anything is typed. */
export const START_ITEMS: readonly LocalItem[] = [
  ...PAGES.filter((p) => ["/attention", "/hosts", "/operator"].includes(p.id)),
  ...ACTIONS.filter((a) => ["add-host", "new-note"].includes(a.id)),
];
