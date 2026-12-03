/**
 * Ranking for what the page searches itself (settings, pages, actions), on the hub's scale so
 * the two mix in one list. The word matching mirrors the hub's (`search_text.rs`): exact, same
 * stem, prefix (more for the word still being typed), one typo from four letters, two from
 * eight, never a typo in a word with digits. The scoring is the hub's bands without word
 * rarity, which a catalogue of a few hundred lines does not need.
 */

/** A word of a text with where it sits, in UTF-16 units like the hub's marks. */
type Token = { text: string; start: number; end: number };

/** Lowercased, accents removed, so "Café" and "cafe" meet. */
export function fold(text: string): string {
  return text.normalize("NFKD").replace(/\p{M}/gu, "").toLowerCase().replace(/ё/g, "е");
}

/** The words of a text: runs of letters and digits, with their places in the original. */
export function tokens(text: string): Token[] {
  const out: Token[] = [];
  for (const m of text.matchAll(/[\p{L}\p{N}]+/gu)) {
    out.push({ text: fold(m[0]), start: m.index, end: m.index + m[0].length });
  }
  return out;
}

const hasDigit = (word: string) => /\d/.test(word);

/** A light English stem, so "backups" meets "backup" and "restarted" meets "restart". */
export function stem(word: string): string {
  if (word.length <= 3 || hasDigit(word)) return word;
  for (const [suffix, min] of [
    ["ies", 5],
    ["ing", 6],
    ["ed", 5],
  ] as const) {
    if (word.length >= min && word.endsWith(suffix)) return word.slice(0, -suffix.length);
  }
  if (word.endsWith("es") && /(s|x|z|ch|sh)$/.test(word.slice(0, -2))) return word.slice(0, -2);
  if (word.endsWith("s") && !word.endsWith("ss")) return word.slice(0, -1);
  return word;
}

/** Edits between two words, a swap of neighbours counting as one; `null` past `max`. */
export function distance(a: string, b: string, max: number): number | null {
  if (Math.abs(a.length - b.length) > max) return null;
  const width = b.length + 1;
  const cells = new Array<number>((a.length + 1) * width).fill(0);
  const get = (i: number, j: number) => cells[i * width + j] ?? 0;
  for (let j = 0; j < width; j++) cells[j] = j;
  for (let i = 1; i <= a.length; i++) {
    cells[i * width] = i;
    let best = i;
    for (let j = 1; j <= b.length; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      let d = Math.min(get(i - 1, j) + 1, get(i, j - 1) + 1, get(i - 1, j - 1) + cost);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) {
        d = Math.min(d, get(i - 2, j - 2) + 1);
      }
      cells[i * width + j] = d;
      best = Math.min(best, d);
    }
    if (best > max) return null;
  }
  const d = get(a.length, b.length);
  return d <= max ? d : null;
}

/** How well query word `q` meets text word `t`: 1 for the same word, down to 0.3; 0 for none. */
export function wordMatch(
  q: string,
  t: string,
  typing: boolean,
): { quality: number; chars?: number } {
  if (q === t) return { quality: 1 };
  if (t.startsWith(q) && (typing || q.length >= 2)) {
    const ratio = q.length / t.length;
    return { quality: typing ? 0.75 + 0.2 * ratio : 0.55 + 0.3 * ratio, chars: q.length };
  }
  if (hasDigit(q) || hasDigit(t) || q.length < 4) return { quality: 0 };
  if (stem(q) === stem(t)) return { quality: 0.95 };
  const d = distance(q, t, q.length >= 8 ? 2 : 1);
  if (d !== null) return { quality: d === 1 ? 0.7 : 0.55 };
  if (typing && t.length > q.length && distance(q, t.slice(0, q.length), 1) !== null) {
    return { quality: 0.5, chars: q.length };
  }
  return { quality: t.includes(q) ? 0.3 : 0 };
}

/** A search text taken apart: its words, and whether the last one is still being typed. */
export type Query = { words: string[]; typing: boolean };

/** The query of a typed text. */
export function parseQuery(text: string): Query {
  const words = [...new Set(tokens(text).map((t) => t.text))].slice(0, 8);
  return { words, typing: /[\p{L}\p{N}]$/u.test(text) };
}

/** What a local item offers the query. */
export type Haystack = { title: string; keys?: string; body?: string };

/** A local item that matched: its score on the hub's scale and the title's marked ranges. */
export type Scored = { score: number; marks: Array<[number, number]> };

const SOLID = 0.5;

/**
 * The score of one item: every query word must start or meet a word of the title, the keys or
 * the body. An exact title leads, then a title that starts with the query, then one holding
 * every word, then a match further down.
 */
export function scoreLocal(query: Query, hay: Haystack): Scored | null {
  const { words, typing } = query;
  if (words.length === 0) return null;
  const title = tokens(hay.title);
  const keys = tokens(hay.keys ?? "");
  const body = tokens(hay.body ?? "");
  const at = (i: number) => typing && i === words.length - 1;
  const word = (i: number) => words[i] ?? "";
  const best = (list: Token[], i: number) =>
    list.reduce((top, t) => Math.max(top, wordMatch(word(i), t.text, at(i)).quality), 0);
  let text = 0;
  for (let i = 0; i < words.length; i++) {
    const found = Math.max(3 * best(title, i), 2 * best(keys, i), 0.7 * best(body, i));
    if (found === 0) return null;
    text += found / 3;
  }
  let rel = text / words.length;
  const starts = (i: number) => {
    const t = title[i];
    return t ? wordMatch(word(i), t.text, at(i)).quality : 0;
  };
  if (title.length === words.length && words.every((_, i) => starts(i) >= 0.9)) rel += 0.55;
  else if (title.length >= words.length && words.every((_, i) => starts(i) >= SOLID)) {
    rel += 0.35;
  } else if (words.every((_, i) => best(title, i) >= SOLID)) rel += 0.1;
  const marks: Array<[number, number]> = [];
  for (const t of title) {
    for (let i = 0; i < words.length; i++) {
      const m = wordMatch(word(i), t.text, at(i));
      if (m.quality >= SOLID) {
        marks.push([t.start, m.chars ? Math.min(t.start + m.chars, t.end) : t.end]);
        break;
      }
    }
  }
  return { score: Math.round(100 * rel * 10) / 10, marks };
}
