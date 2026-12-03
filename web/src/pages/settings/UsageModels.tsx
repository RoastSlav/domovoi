/**
 * Each provider and model called this month, most expensive first: calls, failures, tokens,
 * the average time of a call and the cost, with the month's total underneath.
 */
import type { components } from "../../api/schema";
import { SOURCE, duration, fullTokens, money } from "./usageFormat";
import styles from "./Usage.module.css";

type Usage = components["schemas"]["UsageDto"];
type Slice = components["schemas"]["UsageSliceDto"];

function Cells({ s }: { s: Slice }) {
  return (
    <>
      <td>{s.calls.toLocaleString("en-US")}</td>
      <td data-tone={s.failed > 0 ? "ochre" : undefined}>{s.failed}</td>
      <td>
        {fullTokens(s.tokens_in)}
        {s.cache_read + s.cache_write > 0 && (
          <small>
            {s.cache_read > 0 && `${fullTokens(s.cache_read)} from cache`}
            {s.cache_read > 0 && s.cache_write > 0 && " · "}
            {s.cache_write > 0 && `${fullTokens(s.cache_write)} cached`}
          </small>
        )}
      </td>
      <td>{fullTokens(s.tokens_out)}</td>
      <td>{s.calls > 0 ? duration(s.avg_latency_ms) : "–"}</td>
      <td>{money(s.cost_usd)}</td>
    </>
  );
}

/** The table. */
export function UsageModels({ usage }: { usage: Usage }) {
  return (
    <div className={styles.tableWrap}>
      <table className={styles.table}>
        <caption className="visually-hidden">Model usage this month, by model</caption>
        <thead>
          <tr>
            <th scope="col">Model</th>
            <th scope="col">Calls</th>
            <th scope="col">Failed</th>
            <th scope="col">Tokens in</th>
            <th scope="col">Tokens out</th>
            <th scope="col">Average time</th>
            <th scope="col">Cost</th>
          </tr>
        </thead>
        <tbody>
          {usage.models.map((m) => (
            <tr key={`${m.provider}/${m.model ?? ""}`}>
              <th scope="row">
                <span className={styles.modelName}>{m.model ?? "model not recorded"}</span>
                <small>
                  {m.provider}
                  {m.priced_by && ` · priced by ${SOURCE[m.priced_by]}`}
                </small>
              </th>
              <Cells s={m.usage} />
            </tr>
          ))}
        </tbody>
        {usage.models.length > 1 && (
          <tfoot>
            <tr>
              <th scope="row">All models</th>
              <Cells s={usage.total} />
            </tr>
          </tfoot>
        )}
      </table>
    </div>
  );
}
