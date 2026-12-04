/** The default order of the operations list. */

/** The order statuses are listed in: what waits for a person, then what moves, then the rest. */
const STATUS_ORDER = [
  "waiting_approval",
  "waiting_user",
  "running",
  "waiting_agent",
  "waiting_timer",
  "paused",
  "queued",
  "escalated",
  "failed",
  "succeeded",
  "cancelled",
];

/** `items` grouped by status in that order, newest first inside a status as the hub sent them. */
export function byStatus<T extends { status: string }>(items: readonly T[]): T[] {
  const rank = (status: string) => {
    const at = STATUS_ORDER.indexOf(status);
    return at === -1 ? STATUS_ORDER.length : at;
  };
  return items
    .map((item, at) => ({ item, at }))
    .sort((a, b) => rank(a.item.status) - rank(b.item.status) || a.at - b.at)
    .map(({ item }) => item);
}
