/**
 * Icons inside a select's open list. An `<option>` holds text only, so where the browser draws
 * the list in the design its icon is a CSS mask painted in the text colour, built once from the
 * same path data `Icon` draws. Browsers without customizable selects show the words alone.
 */
import { iconPath, type IconName } from "./icons";

const made = new Set<IconName>();
let sheet: CSSStyleSheet | null = null;

function svgUrl(name: IconName): string {
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" ` +
    `stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="${iconPath(name)}"/></svg>`;
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}")`;
}

/** The class that puts `name` before an option's words. */
export function optionIconClass(name: IconName): string {
  const cls = `option-icon-${name}`;
  if (made.has(name) || typeof document === "undefined") return cls;
  if (!sheet && "adoptedStyleSheets" in document && typeof CSSStyleSheet === "function") {
    try {
      sheet = new CSSStyleSheet();
      document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
    } catch {
      sheet = null;
    }
  }
  if (sheet && typeof sheet.insertRule === "function") {
    sheet.insertRule(`.${cls}::before { mask-image: ${svgUrl(name)}; }`);
  }
  made.add(name);
  return cls;
}
