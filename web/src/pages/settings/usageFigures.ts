/**
 * The four figures at the top of the usage card. With known prices they are money: spent, the
 * average day, the month's end at this pace and the tokens. When no call had a price, money would
 * read "$0.00" three times, so they are what was measured instead: calls, tokens a day, tokens
 * by the month's end, and the tokens split in and out.
 */
import type { components } from "../../api/schema";
import { dayName, duration, money, smallMoney, tokens } from "./usageFormat";

type Usage = components["schemas"]["UsageDto"];

/** One figure: what it is, its value, and a line that puts it in context. */
export type Figure = { label: string; value: string; note: string };

const plural = (n: number, one: string, many: string) =>
  `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;

/** The figures for a month with at least one call. */
export function figures(usage: Usage): Figure[] {
  const { total, budget_usd: budget, days_elapsed: days, days_in_month: monthDays } = usage;
  const end = dayName(usage.month, monthDays);
  const over = `over ${plural(days, "day", "days")}`;
  const answered = total.calls - total.failed;
  const split: Figure = {
    label: "Tokens",
    value: `${tokens(total.tokens_in)} in · ${tokens(total.tokens_out)} out`,
    note: `${tokens(answered > 0 ? Math.round((total.tokens_in + total.tokens_out) / answered) : 0)} a call on average`,
  };

  if (total.cost_usd === 0) {
    const all = total.tokens_in + total.tokens_out;
    return [
      {
        label: "Calls",
        value: total.calls.toLocaleString("en-US"),
        note: `${total.failed} failed · ${duration(total.avg_latency_ms)} each on average`,
      },
      { label: "Tokens a day", value: tokens(Math.round(all / days)), note: over },
      {
        label: "At this pace",
        value: `${tokens(Math.round((all / days) * monthDays))} tokens`,
        note: `by ${end}`,
      },
      split,
    ];
  }

  const perDay = total.cost_usd / days;
  const atEnd = perDay * monthDays;
  const share = budget ? total.cost_usd / budget : 0;
  return [
    {
      label: "Spent",
      value: money(total.cost_usd),
      note: budget
        ? `of ${money(budget)} budget · ${Math.round(share * 100)} %`
        : `${plural(total.calls, "call", "calls")} · ${smallMoney(total.cost_usd / Math.max(answered, 1))} a call`,
    },
    { label: "Average day", value: money(perDay), note: over },
    {
      label: "At this pace",
      value: money(atEnd),
      note: budget
        ? atEnd > budget
          ? `by ${end}, ${money(atEnd - budget)} over budget`
          : `by ${end}, within budget`
        : `by ${end}; no monthly budget set`,
    },
    split,
  ];
}
