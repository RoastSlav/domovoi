import { describe, expect, it } from "vitest";
import {
  defaultAt,
  describe as describeField,
  lockedBy,
  originOf,
  patchOf,
  shortHelp,
  statedDefault,
  stepUpWhy,
  valueAt,
  withDraft,
} from "./model";

const schema = {
  $defs: {
    Backup: {
      properties: { keep: { default: 7, description: "Backups kept. Default `7`." } },
    },
    Discord: { properties: { enabled: { default: true } } },
  },
  properties: {
    backup: { $ref: "#/$defs/Backup" },
    discord: { anyOf: [{ $ref: "#/$defs/Discord" }, { type: "null" }] },
  },
};

describe("settings model", () => {
  it("reads a nested value and nothing past a missing key", () => {
    const values = { notify: { digest: { time: "07:00" } } };
    expect(valueAt(values, "notify.digest.time")).toBe("07:00");
    expect(valueAt(values, "notify.quiet_hours.start")).toBeUndefined();
  });

  it("finds defaults and descriptions through references and optional sections", () => {
    expect(defaultAt(schema, "backup.keep")).toBe(7);
    expect(defaultAt(schema, "discord.enabled")).toBe(true);
    expect(defaultAt(schema, "backup.dir")).toBeNull();
    expect(describeField(schema, "backup.keep")).toBe("Backups kept. Default 7.");
  });

  it("takes a field's origin from the nearest listed parent and locks file and env fields", () => {
    const fields = { "packages.owner_keys": "file", "hub.data_dir": "env:DOMOVOI_HUB__DATA_DIR" };
    expect(originOf(fields, "packages.owner_keys.0.id")).toBe("file");
    expect(originOf(fields, "hub.name")).toBe("default");
    expect(lockedBy("file")).toBe("file");
    expect(lockedBy("env:DOMOVOI_HUB__DATA_DIR")).toBe("env");
    expect(lockedBy("ui")).toBeNull();
  });

  it("drops a change that puts back the saved value", () => {
    const once = withDraft({}, "hub.name", "attic", "domovoi");
    expect(once).toEqual({ "hub.name": "attic" });
    expect(withDraft(once, "hub.name", "domovoi", "domovoi")).toEqual({});
  });

  it("nests changes like hub.toml, with null to unset and secrets as operations", () => {
    expect(
      patchOf({
        "notify.digest.time": "07:00",
        "notify.digest.enabled": false,
        "notify.quiet_hours.start": null,
        "discord.bot_token": { set: "t" },
      }),
    ).toEqual({
      notify: { digest: { time: "07:00", enabled: false }, quiet_hours: { start: null } },
      discord: { bot_token: { set: "t" } },
    });
  });

  it("reads a default stated in words and keeps help to its first sentence", () => {
    expect(statedDefault("How often it runs. Default `1m`.".replace(/`/g, ""))).toBe("1m");
    expect(statedDefault('Local time it is sent. Default "09:00".')).toBe("09:00");
    expect(statedDefault('When quiet hours begin, such as "00:00".')).toBe("00:00");
    expect(statedDefault("Spending cap per month. Optional.")).toBeNull();
    expect(
      shortHelp("The longest the model may stay silent. Answers are streamed. Default 2m."),
    ).toBe("The longest the model may stay silent. Default 2m.");
  });

  it("asks the password for the same changes as the hub", () => {
    expect(stepUpWhy("discord.channel_id", "1")).toBeNull();
    expect(stepUpWhy("discord.allowed_user_ids", ["1"])).toContain("approve");
    expect(stepUpWhy("telegram.allowed_user_ids", ["1"])).toContain("approve");
    expect(stepUpWhy("telegram.chat_id", "-1")).toBeNull();
    expect(stepUpWhy("discord.bot_token", { set: "x" })).toContain("secret");
    expect(stepUpWhy("backup.keep", 3)).not.toBeNull();
    expect(stepUpWhy("backup.dir", "/srv")).toBeNull();
    expect(stepUpWhy("llm.primary.cli.preset", "claude")).not.toBeNull();
    expect(stepUpWhy("llm.primary.model", "x")).toBeNull();
    expect(stepUpWhy("webhooks.alerts", null)).not.toBeNull();
    expect(stepUpWhy("policy.permit_ttl", "10m")).not.toBeNull();
    expect(stepUpWhy("policy.shadow", true)).toBeNull();
  });
});
