import { describe, expect, it } from "vitest";
import { localizeTimes } from "./localTimes";

const SOFIA = "Europe/Sofia";

describe("localizeTimes", () => {
  it("converts a date and time without seconds", () => {
    expect(localizeTimes("At 2026-12-04 15:42 UTC it fell.", undefined, SOFIA)).toBe(
      "At 2026-12-04 17:42 it fell.",
    );
  });

  it("keeps the seconds when there are some", () => {
    expect(localizeTimes("2026-12-04 15:42:07 UTC", undefined, SOFIA)).toBe("2026-12-04 17:42:07");
  });

  it("converts a bare time using the reference day for the offset", () => {
    expect(localizeTimes("Muted until 08:13 UTC", "2026-07-01T10:00:00Z", SOFIA)).toBe(
      "Muted until 11:13",
    );
    expect(localizeTimes("Muted until 08:13 UTC", "2026-12-01T10:00:00Z", SOFIA)).toBe(
      "Muted until 10:13",
    );
  });

  it("moves a date-time past midnight into the next local day", () => {
    expect(localizeTimes("2026-12-31 23:30 UTC", undefined, SOFIA)).toBe("2027-01-01 01:30");
  });

  it("leaves text without times unchanged", () => {
    const t = "Disk at 91% since 12:30 on host a-1, usage by UTC calendar day";
    expect(localizeTimes(t, undefined, SOFIA)).toBe(t);
  });

  it("converts several times in one string", () => {
    expect(
      localizeTimes(
        "From 2026-12-04 10:00 UTC to 2026-12-04 22:30 UTC, then 08:13 UTC",
        "2026-12-04T00:00:00Z",
        SOFIA,
      ),
    ).toBe("From 2026-12-04 12:00 to 2026-12-05 00:30, then 10:13");
  });
});
