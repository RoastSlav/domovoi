/**
 * The machine icons a host can wear: the hub's icon ids (its guess, or the owner's choice) to
 * the drawing and the word for each. Every view that draws a host draws it from here.
 */
import type { IconName } from "./icons";

/** One machine icon. */
export type HostIconInfo = { id: string; icon: IconName; label: string };

/** Every machine icon, in the order the picker offers them. */
export const HOST_ICONS: readonly HostIconInfo[] = [
  { id: "server", icon: "hostTower", label: "Server" },
  { id: "rack", icon: "hostRack", label: "Rack server" },
  { id: "nas", icon: "hostNas", label: "NAS" },
  { id: "board", icon: "hostBoard", label: "Raspberry Pi or board" },
  { id: "mini_pc", icon: "hostMiniPc", label: "Mini PC" },
  { id: "desktop", icon: "hostDesktop", label: "Desktop" },
  { id: "laptop", icon: "hostLaptop", label: "Laptop" },
  { id: "gpu", icon: "hostGpu", label: "GPU or AI server" },
  { id: "vm", icon: "hostVm", label: "Virtual machine" },
  { id: "container", icon: "hostContainer", label: "Container" },
  { id: "cloud", icon: "hostCloud", label: "Cloud or VPS" },
  { id: "router", icon: "hostRouter", label: "Router" },
  { id: "firewall", icon: "hostFirewall", label: "Firewall" },
  { id: "media", icon: "hostMedia", label: "Media box" },
];

/** The icon for a hub icon id; an id this UI does not know yet draws as a plain server. */
export function hostIconInfo(id: string | null | undefined): HostIconInfo {
  return HOST_ICONS.find((i) => i.id === id) ?? HOST_ICONS[0]!;
}
