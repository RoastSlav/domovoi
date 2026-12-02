import { describe, expect, it } from "vitest";
import { job, target } from "./testing";
import { bytes, jobActive, jobLook, latestTargets, targetActions } from "./tone";

describe("package job states", () => {
  it("reads each host by its latest attempt only", () => {
    const j = job([
      target({ attempt: 1, status: "failed" }),
      target({ id: "t-2", attempt: 2, status: "succeeded" }),
    ]);
    expect(latestTargets(j).map((t) => t.status)).toEqual(["succeeded"]);
    expect(jobActive(j)).toBe(false);
  });

  it("calls a job running while any host is still queued, whatever the hub's status says", () => {
    const j = job([target(), target({ id: "t-2", host_id: "id-pi", status: "queued" })], {
      status: "partial",
    });
    expect(jobLook(j).label).toBe("Running");
  });

  it("calls a job whose every host was cancelled cancelled, not failed", () => {
    expect(jobLook(job([target({ status: "cancelled" })], { status: "failed" })).label).toBe(
      "Cancelled",
    );
  });

  it("calls a job where no host ran not run, not failed", () => {
    const j = job(
      [target({ status: "not_run" }), target({ id: "t-2", host_id: "id-pi", status: "not_run" })],
      {
        status: "failed",
      },
    );
    expect(jobLook(j)).toMatchObject({ label: "Not run", tone: "ochre" });
  });

  it("allows retry only after a failure, a not-run or an unknown outcome, and cancel only while queued", () => {
    expect(targetActions("failed")).toEqual({ retry: true, cancel: false });
    expect(targetActions("outcome_unknown")).toEqual({ retry: true, cancel: false });
    expect(targetActions("cancelled")).toEqual({ retry: false, cancel: false });
    expect(targetActions("queued")).toEqual({ retry: false, cancel: true });
    expect(targetActions("dispatched")).toEqual({ retry: false, cancel: false });
  });

  it("writes sizes in plain units", () => {
    expect(bytes(512)).toBe("512 B");
    expect(bytes(3 * 1024 * 1024)).toBe("3.0 MB");
    expect(bytes(1536 * 1024 * 1024)).toBe("1.5 GB");
  });
});
