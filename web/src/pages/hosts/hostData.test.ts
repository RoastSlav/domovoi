import { describe, expect, it } from "vitest";
import { checkInfo } from "./checkCatalog";
import { levelsSentence, problems } from "./checkSettings";
import { healthGroups } from "./health";
import { splitMessage, shortTarget } from "./logs";
import { glimpse, parseProfile } from "./profile";

const markdown = [
  "# Host profile: nas",
  "",
  "Agent version 0.0.10.",
  "",
  "## Summary",
  "",
  "Debian on x86_64, kernel 6.1.0",
  "4 logical CPUs, 8 GiB memory",
  "",
  "## Recent changes",
  "",
  '- 2026-12-01 23:24 UTC: read skill "restart_unit (Write)" added',
  "",
  "## Details",
  "",
  "### Overview",
  "",
  "```",
  "uptime: 3h 2m",
  "load: 0.10 0.20 0.30",
  "memory: 5.5 GiB available of 7.8 GiB",
  "disks:",
  "  / (ext4): 20.0 GiB free of 100.0 GiB (20%)",
  "```",
  "",
  "### Containers",
  "",
  "The tool did not answer: rejected by agent: Unavailable: Docker is not enabled on this host; set [docker] enabled = true in agent.toml",
  "",
  "### Listening ports",
  "",
  "```",
  "0.0.0.0:22/tcp",
  "[::]:443/tcp",
  "```",
  "",
  "### Not collected",
  "",
  "```",
  "These read skills need arguments, so the profile does not run them: disk_usage_top, journal_errors.",
  "```",
].join("\n");

const sections = [
  { title: "Overview", ok: true },
  { title: "Containers", ok: false },
  { title: "Listening ports", ok: true },
  { title: "Not collected", ok: true },
];

describe("reading the host profile", () => {
  const parsed = parseProfile({ collected_at: "2026-12-01T23:00:00Z", markdown, sections });

  it("reads the machine, its vitals and what changed", () => {
    expect(parsed.system).toBe("Debian on x86_64, kernel 6.1.0");
    expect(parsed.hardware).toBe("4 logical CPUs, 8 GiB memory");
    expect(parsed.agent).toBe("0.0.10");
    expect(parsed.vitals.memory).toEqual({ availableGib: 5.5, totalGib: 7.8 });
    expect(parsed.vitals.disks).toEqual([{ mount: "/", fs: "ext4", freeGib: 20, totalGib: 100 }]);
    expect(parsed.changes).toEqual([
      { at: "2026-12-01T23:24:00Z", what: 'read skill "restart_unit (Write)" added' },
    ]);
    expect(parsed.notCollected).toEqual(["disk_usage_top", "journal_errors"]);
  });

  it("says plainly why a tool did not answer, and where to fix it", () => {
    const containers = parsed.sections.find((s) => s.title === "Containers")!;
    expect(containers.ok).toBe(false);
    expect(containers.reason).toBe("Docker is not enabled on this host.");
    expect(containers.fix?.label).toBe("Turn on container checks");
  });

  it("gives each answered tool a glimpse of what it saw", () => {
    const ports = parsed.sections.find((s) => s.title === "Listening ports")!;
    expect(glimpse(ports)).toBe("2 listening sockets");
    expect(parsed.sections.map((s) => s.title)).not.toContain("Not collected");
  });
});

describe("reading agent log lines", () => {
  it("splits the message from its fields, keeping spaces inside values", () => {
    expect(
      splitMessage("collecting the host profile host=nas why=the host has no profile"),
    ).toEqual({
      text: "collecting the host profile",
      fields: [
        { key: "host", value: "nas" },
        { key: "why", value: "the host has no profile" },
      ],
    });
  });

  it("shortens the module that logged a line", () => {
    expect(shortTarget("domovoi_hub::agent_server::session")).toBe("hub::session");
  });
});

describe("check levels", () => {
  it("says a check's levels in a sentence", () => {
    expect(levelsSentence(checkInfo("temperature.cpu"), { warning_c: 80, critical_c: 90 })).toBe(
      "Warns at 80 °C, critical at 90 °C",
    );
  });

  it("refuses a critical free-space level above the warning level", () => {
    expect(
      problems(checkInfo("disk.free"), { warning_free_pct: 5, critical_free_pct: 10 }),
    ).toEqual({ critical_free_pct: "The critical level must be at or below the warning level." });
  });
});

describe("health now", () => {
  it("sets free space against the disk's levels, worst check first", () => {
    const fact = (key: string, value: string, unit = "GiB") => ({
      key,
      label: key,
      value,
      unit,
      observed_at: "2026-12-01T23:00:00Z",
    });
    const groups = healthGroups(
      [fact("disk./.free_gib", "5"), fact("temperature.cpu.max_c", "40", "°C")],
      {
        uptime: null,
        load: null,
        memory: null,
        swap: null,
        disks: [{ mount: "/", fs: "ext4", freeGib: 5, totalGib: 100 }],
      },
      [],
    );
    expect(groups[0]!.check).toBe("disk.free");
    expect(groups[0]!.tone).toBe("red");
    expect(groups[0]!.readings[0]).toMatchObject({
      value: "5 GiB free",
      sub: "of 100 GiB · 5 % free",
    });
  });

  it("shows SMART as one row per disk in disk order, and says when a disk was asleep", () => {
    const fact = (key: string, value: string, at: string, unit: string | null = null) => ({
      key,
      label: key,
      value,
      unit,
      observed_at: at,
    });
    const now = "2026-12-09T12:00:00Z";
    const groups = healthGroups(
      [
        fact("smart.sdb.temperature_c", "36", now, "°C"),
        fact("smart.sda.health", "PASSED", now),
        fact("smart.sdb.health", "PASSED", now),
        fact("smart.sda.temperature_c", "32", now, "°C"),
        fact("smart.sda.kind", "SATA", now),
        fact("smart.sda.model", "WDC WD40EFRX-68N32N0", now),
        fact("smart.sda.power_on_hours", "20000", now),
        fact("smart.sdd.health", "PASSED", "2026-12-09T07:00:00Z"),
      ],
      { uptime: null, load: null, memory: null, swap: null, disks: [] },
      [],
    );
    const smart = groups.find((g) => g.check === "smart.health")!;
    expect(smart.readings.map((r) => [r.name, r.value, r.sub])).toEqual([
      ["sda · SATA · 32 °C", "PASSED", "WDC WD40EFRX-68N32N0 · 20000 h"],
      ["sdb · 36 °C", "PASSED", null],
      ["sdd", "PASSED", "asleep, read 5 h before the others"],
    ]);
  });

  it("puts image ages in a card of their own, oldest first, apart from missing containers", () => {
    const fact = (key: string, label: string, value: string) => ({
      key,
      label,
      value,
      unit: "days",
      observed_at: "2026-12-01T23:00:00Z",
    });
    const groups = healthGroups(
      [
        fact("container.npm.image_age_days", "Image age of npm", "20.36"),
        fact("container.cadvisor.image_age_days", "Image age of cadvisor", "349.46"),
        fact("containers.expected_running", "Containers expected running", "12"),
      ],
      { uptime: null, load: null, memory: null, swap: null, disks: [] },
      [],
    );
    const ages = groups.find((g) => g.title === "Image age")!;
    expect(ages.check).toBe("");
    expect(ages.readings.map((r) => [r.name, r.value])).toEqual([
      ["cadvisor", "349.5 days"],
      ["npm", "20.4 days"],
    ]);
    const missing = groups.find((g) => g.check === "container.expected_down")!;
    expect(missing.readings.map((r) => r.name)).toEqual(["Containers expected running"]);
    expect(new Set(groups.map((g) => g.id)).size).toBe(groups.length);
  });

  it("drops a value that only repeats the label, so the card stays readable", () => {
    const fact = (key: string, label: string, value: string) => ({
      key,
      label,
      value,
      unit: null,
      observed_at: "2026-12-09T12:00:00Z",
    });
    const groups = healthGroups(
      [
        fact(
          "containers.expected_running",
          "Expected containers running",
          "24/25 expected containers running",
        ),
      ],
      { uptime: null, load: null, memory: null, swap: null, disks: [] },
      [],
    );
    const missing = groups.find((g) => g.check === "container.expected_down")!;
    expect(missing.readings.map((r) => [r.name, r.value])).toEqual([
      ["Expected containers running", "24/25"],
    ]);
  });
});
