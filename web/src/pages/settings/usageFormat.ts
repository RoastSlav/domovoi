/** How the usage card writes money, prices, tokens, durations and days. */
import type { components } from "../../api/schema";

/** Dollars: cents always, a tiny but real cost as "<$0.01", thousands grouped. */
export function money(usd: number): string {
  if (usd > 0 && usd < 0.01) return "<$0.01";
  return `$${usd.toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
}

/** A cost per call, where a fraction of a cent matters: up to four places. */
export function smallMoney(usd: number): string {
  if (usd === 0) return "$0";
  if (usd >= 0.01) return money(usd);
  return `$${usd.toFixed(4)}`;
}

/** Tokens, short: 950, 14.9k, 1.2M. */
export function tokens(n: number): string {
  if (n < 1000) return String(n);
  if (n < 1_000_000) return `${(n / 1000).toFixed(n < 10_000 ? 1 : 0)}k`;
  return `${(n / 1_000_000).toFixed(1)}M`;
}

/** A price per million tokens: $3.00, $0.30, $0.187, $0.075. */
export function perMillion(usd: number): string {
  if (usd === 0) return "free";
  if (usd >= 1) return money(usd);
  const [whole, part = ""] = String(Number(usd.toPrecision(3))).split(".");
  return `$${whole}.${part.padEnd(2, "0")}`;
}

/** Where a price came from, as the table says it. */
export const SOURCE: Record<components["schemas"]["PriceSourceDto"], string> = {
  reported: "the provider's bill",
  provider_list: "the provider's price list",
  public_list: "the public price list",
  manual: "your backup price",
};

/** Tokens in full, for the table and screen readers. */
export const fullTokens = (n: number) => n.toLocaleString("en-US");

/** A call's time: 850 ms, 2.7 s, 1 min 5 s. */
export function duration(ms: number): string {
  if (ms < 1000) return `${ms} ms`;
  if (ms < 60_000) return `${(ms / 1000).toFixed(1)} s`;
  const s = Math.round(ms / 1000);
  return `${Math.floor(s / 60)} min ${s % 60} s`;
}

/** "Oct 2" from a month ("2026-10") and a day number. */
export function dayName(month: string, day: number): string {
  const [y, m] = month.split("-").map(Number);
  return new Date(Date.UTC(y ?? 1970, (m ?? 1) - 1, day)).toLocaleDateString("en-US", {
    month: "short",
    day: "numeric",
    timeZone: "UTC",
  });
}
