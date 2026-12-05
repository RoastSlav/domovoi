import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";

const sections = readFileSync("src/pages/incidents/Sections.module.css", "utf8");

describe("AskSection layout", () => {
  it("lets the composer box fill the incident's Ask card instead of a centred column", () => {
    const rule = /\.askCard \.askBox\s*\{([^}]*)\}/.exec(sections);
    expect(rule?.[1]).toMatch(/max-width:\s*none/);
    expect(rule?.[1]).toMatch(/margin-inline:\s*0/);
  });
});
