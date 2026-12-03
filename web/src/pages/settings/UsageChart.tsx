/**
 * The month as one bar per day: what was spent each day, or the tokens used when no call had a
 * price. Hovering a day, or moving along with the arrow keys, shows that day's figures above the
 * bars. Days still to come are an empty slot on the baseline. A table holds the same figures for
 * screen readers.
 */
import { useState, type CSSProperties, type KeyboardEvent } from "react";
import type { components } from "../../api/schema";
import { dayName, duration, fullTokens, money, tokens } from "./usageFormat";
import styles from "./Usage.module.css";

type Usage = components["schemas"]["UsageDto"];
type Slice = components["schemas"]["UsageSliceDto"];

/** The chart for one month. */
export function UsageChart({ usage }: { usage: Usage }) {
  const byDay = new Map(usage.days.map((d) => [Number(d.date.slice(8, 10)), d.usage]));
  const priced = usage.days.some((d) => d.usage.cost_usd > 0);
  const value = (s: Slice | undefined) =>
    s === undefined ? 0 : priced ? s.cost_usd : s.tokens_in + s.tokens_out;
  const show = (n: number) => (priced ? money(n) : `${tokens(n)} tokens`);
  const days = Array.from({ length: usage.days_in_month }, (_, i) => i + 1);
  const top = Math.max(...days.map((d) => value(byDay.get(d))), 0);
  const today = usage.days_elapsed;
  const [active, setActive] = useState<number | null>(null);
  const shown = active ?? today;
  const slice = byDay.get(shown);

  const keyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (step === 0) return;
    e.preventDefault();
    setActive(Math.min(today, Math.max(1, shown + step)));
  };
  const title = priced ? "Spend each day" : "Tokens each day";
  const columns = { "--days": usage.days_in_month } as CSSProperties;

  return (
    <figure className={styles.chart}>
      <figcaption className={styles.chartHead}>
        <span className={styles.chartTitle}>{title}</span>
        <span className={styles.readout} aria-live="polite">
          <strong>{dayName(usage.month, shown)}</strong>
          {slice
            ? ` · ${show(value(slice))} · ${slice.calls} ${slice.calls === 1 ? "call" : "calls"}${
                priced ? ` · ${tokens(slice.tokens_in + slice.tokens_out)} tokens` : ""
              }`
            : shown > today
              ? " · still to come"
              : " · no calls"}
        </span>
      </figcaption>
      <div
        className={styles.plot}
        style={columns}
        role="group"
        aria-label={`${title}. Use the arrow keys to read each day.`}
        tabIndex={0}
        onKeyDown={keyDown}
        onPointerLeave={() => setActive(null)}
        onBlur={() => setActive(null)}
      >
        <span className={styles.scale} aria-hidden="true">
          {top > 0 ? show(top) : ""}
        </span>
        {days.map((d) => {
          const v = value(byDay.get(d));
          const later = d > today;
          return (
            <span
              key={d}
              className={styles.day}
              data-active={d === shown || undefined}
              data-later={later || undefined}
              onPointerEnter={() => !later && setActive(d)}
              aria-hidden="true"
            >
              <span
                className={styles.bar}
                style={{ height: top > 0 && v > 0 ? `max(3px, ${(v / top) * 100}%)` : 0 }}
              />
            </span>
          );
        })}
      </div>
      <div className={styles.axis} style={columns} aria-hidden="true">
        {[1, 8, 15, 22, usage.days_in_month].map((d) => (
          <span key={d} style={{ gridColumn: d }}>
            {d}
          </span>
        ))}
      </div>
      <table className="visually-hidden">
        <caption>{title}</caption>
        <thead>
          <tr>
            <th>Day</th>
            <th>Cost</th>
            <th>Calls</th>
            <th>Tokens</th>
            <th>Average time</th>
          </tr>
        </thead>
        <tbody>
          {usage.days.map((d) => (
            <tr key={d.date}>
              <td>{d.date}</td>
              <td>{money(d.usage.cost_usd)}</td>
              <td>{d.usage.calls}</td>
              <td>{fullTokens(d.usage.tokens_in + d.usage.tokens_out)}</td>
              <td>{duration(d.usage.avg_latency_ms)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  );
}
