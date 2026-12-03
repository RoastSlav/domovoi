import { describe, expect, it } from "vitest";
import { isWorking } from "./queries";

describe("which operations are polled", () => {
  it("polls one that works on its own", () => {
    for (const status of ["queued", "running", "waiting_agent", "waiting_timer"]) {
      expect(isWorking(status), status).toBe(true);
    }
  });

  it("leaves ended ones and ones waiting on the owner to the live stream", () => {
    for (const status of [
      "waiting_approval",
      "waiting_user",
      "paused",
      "succeeded",
      "failed",
      "escalated",
      "cancelled",
      undefined,
    ]) {
      expect(isWorking(status), String(status)).toBe(false);
    }
  });
});
