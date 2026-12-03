import { describe, expect, it } from "vitest";
import { timelineSummary } from "./tone";

describe("timelineSummary", () => {
  it("says you instead of the account id", () => {
    expect(timelineSummary("acked by user:01a22818-208a-71a1-9d3d-0d84c63efc40")).toBe(
      "Acknowledged by you",
    );
    expect(timelineSummary("dismissed by user:abc: backups fill it nightly")).toBe(
      "Dismissed as expected by you: backups fill it nightly",
    );
  });

  it("leaves other entries as the hub wrote them", () => {
    expect(timelineSummary("pending -> open")).toBe("pending -> open");
  });
});
