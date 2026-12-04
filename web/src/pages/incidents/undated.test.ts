import { describe, expect, it } from "vitest";
import { undated } from "./CardSection";

describe("undated", () => {
  it("shows a UTC time in local time", () => {
    const r = undated("As of 08:13 UTC, superseded (since updated): Disk is full");
    expect(r.at).toMatch(/^\d\d:\d\d$/);
    expect(r.text).toBe("Disk is full");
    expect(r.why).toBe("since updated");
  });

  it("keeps a time that carries another zone label as written", () => {
    expect(undated("As of 17:42 EEST, superseded (now resolved): Fixed").at).toBe("17:42 EEST");
    expect(undated("As of 17:42 +0530, superseded (since updated): x").at).toBe("17:42 +0530");
  });
});
