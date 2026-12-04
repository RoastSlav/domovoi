import { describe, expect, it } from "vitest";
import { byStatus } from "./order";

describe("byStatus", () => {
  it("lists running work above queued work, keeping the hub's order inside a status", () => {
    const items = [
      { id: "q1", status: "queued" },
      { id: "r1", status: "running" },
      { id: "q2", status: "queued" },
      { id: "w1", status: "waiting_user" },
      { id: "r2", status: "running" },
    ];
    expect(byStatus(items).map((i) => i.id)).toEqual(["w1", "r1", "r2", "q1", "q2"]);
  });
});
