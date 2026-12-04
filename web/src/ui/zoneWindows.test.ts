import { describe, expect, it } from "vitest";
import {
  localClockToUtc,
  localInputToUtcIso,
  utcClockToLocal,
  utcIsoToLocalInput,
  zoneOffsetMinutes,
} from "./localTimes";

const SOFIA = "Europe/Sofia";
const winter = new Date("2026-12-04T12:00:00Z");
const summer = new Date("2026-07-04T12:00:00Z");

describe("local time", () => {
  it("reads the zone's offset for the day asked", () => {
    expect(zoneOffsetMinutes(winter, SOFIA)).toBe(120);
    expect(zoneOffsetMinutes(summer, SOFIA)).toBe(180);
    expect(zoneOffsetMinutes(winter, "UTC")).toBe(0);
  });

  it("shifts a daily clock time both ways with today's offset", () => {
    expect(utcClockToLocal("02:00", SOFIA, winter)).toBe("04:00");
    expect(utcClockToLocal("02:00", SOFIA, summer)).toBe("05:00");
    expect(localClockToUtc("04:00", SOFIA, winter)).toBe("02:00");
  });

  it("wraps a clock time past midnight", () => {
    expect(utcClockToLocal("22:30", SOFIA, winter)).toBe("00:30");
    expect(localClockToUtc("01:00", SOFIA, winter)).toBe("23:00");
    expect(utcClockToLocal("22:00", "America/New_York", winter)).toBe("17:00");
  });

  it("converts a dated instant exactly, across a date change", () => {
    expect(utcIsoToLocalInput("2026-12-06T23:30:00Z", SOFIA)).toBe("2026-12-07T01:30");
    expect(localInputToUtcIso("2026-12-07T01:30", SOFIA)).toBe("2026-12-06T23:30:00Z");
  });

  it("uses the offset in force on the date, not today's", () => {
    expect(localInputToUtcIso("2026-07-04T12:00", SOFIA)).toBe("2026-07-04T09:00:00Z");
    expect(utcIsoToLocalInput("2026-07-04T09:00:00Z", SOFIA)).toBe("2026-07-04T12:00");
  });
});
