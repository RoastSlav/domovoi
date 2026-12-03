import { describe, expect, it } from "vitest";
import { figures } from "./usageFigures";

const slice = (o: Partial<Record<string, number>> = {}) => ({
  calls: 10,
  failed: 1,
  tokens_in: 9_000,
  tokens_out: 900,
  cache_read: 0,
  cache_write: 0,
  cost_usd: 0,
  unpriced_responses: 0,
  avg_latency_ms: 1_500,
  ...o,
});

const month = (cost: number, budget: number | null = null) => ({
  month: "2026-10",
  days_elapsed: 10,
  days_in_month: 31,
  budget_usd: budget,
  total: slice({ cost_usd: cost }),
  days: [],
  models: [],
  prices: [],
  public_prices: true,
});

describe("usage figures", () => {
  it("reads money, the average day and the month's end against the budget when calls are priced", () => {
    const [spent, day, end, split] = figures(month(3, 5));
    expect(spent).toEqual({ label: "Spent", value: "$3.00", note: "of $5.00 budget · 60 %" });
    expect(day?.value).toBe("$0.30");
    expect(end).toEqual({
      label: "At this pace",
      value: "$9.30",
      note: "by Oct 31, $4.30 over budget",
    });
    expect(split?.value).toBe("9.0k in · 900 out");
  });

  it("reads calls and tokens instead of $0.00 when no call had a price", () => {
    const labels = figures(month(0)).map((f) => `${f.label}: ${f.value}`);
    expect(labels).toEqual([
      "Calls: 10",
      "Tokens a day: 990",
      "At this pace: 31k tokens",
      "Tokens: 9.0k in · 900 out",
    ]);
  });
});
