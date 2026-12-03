import { render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { UsagePrices } from "./UsagePrices";
import { perMillion } from "./usageFormat";

const slice = {
  calls: 0,
  failed: 0,
  tokens_in: 0,
  tokens_out: 0,
  cache_read: 0,
  cache_write: 0,
  cost_usd: 0,
  unpriced_responses: 0,
  avg_latency_ms: 0,
};

const usage = (prices: Parameters<typeof UsagePrices>[0]["usage"]["prices"]) => ({
  month: "2026-12",
  days_elapsed: 3,
  days_in_month: 31,
  budget_usd: null,
  total: slice,
  days: [],
  models: [],
  prices,
  public_prices: true,
});

describe("prices now", () => {
  it("shows each model's price per million tokens, cache prices and where they came from", () => {
    render(
      <UsagePrices
        usage={usage([
          {
            slot: "primary",
            model: "anthropic/claude-sonnet-4.5",
            input_per_mtok_usd: 3,
            output_per_mtok_usd: 15,
            cache_read_per_mtok_usd: 0.3,
            cache_write_per_mtok_usd: null,
            source: "provider_list",
          },
        ])}
      />,
    );
    const row = screen.getByRole("row", { name: /claude-sonnet-4\.5/ });
    expect(row).toHaveTextContent("$3.00");
    expect(row).toHaveTextContent("$15.00");
    expect(row).toHaveTextContent("$0.30");
    expect(row).toHaveTextContent("as input");
    expect(perMillion(0.187)).toBe("$0.187");
    expect(perMillion(0.075)).toBe("$0.075");
    expect(row).toHaveTextContent("the provider's price list");
  });

  it("points at the backup price when no source knows a model", () => {
    render(
      <UsagePrices
        usage={usage([
          {
            slot: "secondary",
            model: "llama3",
            input_per_mtok_usd: null,
            output_per_mtok_usd: null,
            source: null,
          },
        ])}
      />,
    );
    const row = screen.getByRole("row", { name: /llama3/ });
    expect(within(row).getByText(/Set a backup price/)).toBeInTheDocument();
  });
});
