import { describe, expect, it } from "vitest";
import { distance, fold, parseQuery, scoreLocal, stem, wordMatch } from "./rank";

const score = (text: string, title: string, keys = "", body = "") =>
  scoreLocal(parseQuery(text), { title, keys, body })?.score ?? 0;

describe("local ranking", () => {
  it("folds case and accents so typed words meet stored ones", () => {
    expect(fold("Café ÉCOLE")).toBe("cafe ecole");
  });

  it("stems plurals and endings without eating short words", () => {
    expect(stem("backups")).toBe("backup");
    expect(stem("notes")).toBe("note");
    expect(stem("boxes")).toBe("box");
    expect(stem("bus")).toBe("bus");
  });

  it("counts a swap of neighbours as one edit and gives up past the limit", () => {
    expect(distance("teh", "the", 1)).toBe(1);
    expect(distance("retention", "retentoin", 2)).toBe(1);
    expect(distance("model", "zzzzz", 2)).toBeNull();
  });

  it("forgives one typo from four letters but never in a word with digits", () => {
    expect(wordMatch("modle", "model", false).quality).toBeGreaterThan(0.5);
    expect(wordMatch("ipv5", "ipv6", false).quality).toBe(0);
  });

  it("ranks an exact title over a title prefix over a match in the keys", () => {
    const exact = score("model", "Model");
    const prefix = score("model", "Model endpoint");
    const keys = score("model", "Operator brain", "model llm");
    expect(exact).toBeGreaterThan(prefix);
    expect(prefix).toBeGreaterThan(keys);
    expect(keys).toBeGreaterThan(0);
  });

  it("gives the word still being typed more credit as a prefix than a finished one", () => {
    const typing = score("retent", "Audit retention");
    const finished = score("retent ", "Audit retention");
    expect(finished).toBeGreaterThan(0);
    expect(typing).toBeGreaterThan(finished);
  });

  it("needs every word to be found somewhere", () => {
    expect(score("audit pizza", "Audit retention")).toBe(0);
  });

  it("marks the matched part of each title word in UTF-16 units", () => {
    const scored = scoreLocal(parseQuery("aud ret"), { title: "Audit retention" });
    expect(scored?.marks).toEqual([
      [0, 3],
      [6, 9],
    ]);
  });
});
