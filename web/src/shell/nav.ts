/** The navigation: groups of pages in the rail, in order. */
import type { IconName } from "../ui/icons";

/** One page reachable from the rail. */
export type NavItem = { to: string; label: string; icon: IconName };

/** A labelled group of pages, separated in the rail by a stitched band. */
export type NavGroup = { label: string; items: NavItem[] };

export const NAV_GROUPS: NavGroup[] = [
  {
    label: "Overview",
    items: [
      { to: "/", label: "Home", icon: "home" },
      { to: "/attention", label: "Attention", icon: "attention" },
    ],
  },
  {
    label: "Work",
    items: [
      { to: "/incidents", label: "Incidents", icon: "incidents" },
      { to: "/operations", label: "Operations", icon: "operations" },
      { to: "/operator", label: "Operator", icon: "operatorNav" },
    ],
  },
  {
    label: "Fleet",
    items: [
      { to: "/hosts", label: "Hosts", icon: "hosts" },
      { to: "/packages", label: "Packages", icon: "packages" },
    ],
  },
  { label: "Knowledge", items: [{ to: "/knowledge", label: "Knowledge", icon: "knowledge" }] },
  {
    label: "Control",
    items: [
      { to: "/policy", label: "Policy", icon: "policy" },
      { to: "/audit", label: "Audit", icon: "audit" },
    ],
  },
];

/** Settings sits apart, at the bottom of the rail. */
export const SETTINGS_ITEM: NavItem = { to: "/settings", label: "Settings", icon: "settings" };

/** The search page: not in the rail (the top bar opens it), but it names the page it is on. */
export const SEARCH_ITEM: NavItem = { to: "/search", label: "Search", icon: "search" };

/** Every rail item, for looking up the current page's title and icon. */
export const ALL_ITEMS: NavItem[] = [...NAV_GROUPS.flatMap((g) => g.items), SETTINGS_ITEM];
