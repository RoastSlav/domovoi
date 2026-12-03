/**
 * What each configured model costs right now, per million tokens, and where that price came
 * from. A model no source knows says so and points at the backup price on its model card.
 */
import type { components } from "../../api/schema";
import { Icon } from "../../ui/icons";
import { SOURCE, perMillion } from "./usageFormat";
import styles from "./Usage.module.css";

type Usage = components["schemas"]["UsageDto"];
type Price = components["schemas"]["ModelPriceDto"];

/** A cache price, which costs what fresh input costs when the source lists none. */
const cachePrice = (usd: number | null | undefined) => (usd == null ? "as input" : perMillion(usd));

function Row({ p }: { p: Price }) {
  const known = p.input_per_mtok_usd != null && p.output_per_mtok_usd != null;
  return (
    <tr>
      <th scope="row">
        <span className={styles.modelName}>{p.model ?? "chosen by the CLI"}</span>
        <small>{p.slot === "primary" ? "Model" : "Fallback model"}</small>
      </th>
      {known ? (
        <>
          <td>{perMillion(p.input_per_mtok_usd ?? 0)}</td>
          <td>{perMillion(p.output_per_mtok_usd ?? 0)}</td>
          <td>{cachePrice(p.cache_read_per_mtok_usd)}</td>
          <td>{cachePrice(p.cache_write_per_mtok_usd)}</td>
          <td>{p.source ? SOURCE[p.source] : ""}</td>
        </>
      ) : (
        <td colSpan={5} data-tone="ochre">
          No price known. Set a backup price on the model card.
        </td>
      )}
    </tr>
  );
}

/** The table, or nothing when no model is configured. */
export function UsagePrices({ usage }: { usage: Usage }) {
  if (usage.prices.length === 0) return null;
  return (
    <div className={styles.tableWrap}>
      <table className={styles.table}>
        <caption className={styles.tableTitle}>Prices now, dollars per million tokens</caption>
        <thead>
          <tr>
            <th scope="col">Model</th>
            <th scope="col">Input</th>
            <th scope="col">Output</th>
            <th scope="col">Cache read</th>
            <th scope="col">Cache write</th>
            <th scope="col">From</th>
          </tr>
        </thead>
        <tbody>
          {usage.prices.map((p, i) => (
            <Row key={`${p.slot}/${p.model ?? i}`} p={p} />
          ))}
        </tbody>
      </table>
      <p className={styles.caveat}>
        <Icon name="info" size={13} />
        {usage.public_prices
          ? "A cost the provider reports for a call comes first; these prices fill in for the rest."
          : "A cost the provider reports for a call comes first. The public price list is off."}
      </p>
    </div>
  );
}
