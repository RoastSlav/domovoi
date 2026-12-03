/**
 * This month's model use, read at a glance: what was spent, the average day, where the month
 * ends at this pace and the tokens, then the budget as a meter when one is set, the days as a
 * chart and each model as a row. Months are UTC calendar months.
 */
import { Icon } from "../../ui/icons";
import { Meter } from "../../ui/Meter";
import { LoadError, Loading } from "../../ui/states";
import { useUsage } from "./queries";
import { UsageChart } from "./UsageChart";
import { UsageModels } from "./UsageModels";
import { UsagePrices } from "./UsagePrices";
import { figures } from "./usageFigures";
import { money } from "./usageFormat";
import styles from "./Usage.module.css";

function Stat({ label, value, note }: { label: string; value: string; note: string }) {
  return (
    <div className={styles.stat}>
      <dt>{label}</dt>
      <dd>
        <span className={styles.value}>{value}</span>
        <span className={styles.note}>{note}</span>
      </dd>
    </div>
  );
}

/** The card's body. */
export function Usage() {
  const query = useUsage();
  if (query.isPending) return <Loading label="Reading this month's model use…" delay={300} />;
  if (query.isError) return <LoadError error={query.error} onRetry={() => void query.refetch()} />;
  const usage = query.data;
  const { total, budget_usd: budget } = usage;
  if (total.calls === 0) {
    return (
      <div className={styles.usage}>
        <p className={styles.empty}>No model calls yet this month.</p>
        <UsagePrices usage={usage} />
      </div>
    );
  }
  const share = budget ? total.cost_usd / budget : null;
  const tone = share === null ? "soft" : share >= 1 ? "red" : share >= 0.8 ? "ochre" : "sage";

  return (
    <div className={styles.usage}>
      <dl className={styles.stats}>
        {figures(usage).map((f) => (
          <Stat key={f.label} {...f} />
        ))}
      </dl>
      {budget != null && share !== null && (
        <Meter
          fill={share}
          tone={tone}
          zones={[{ from: 0.8, to: 1, tone: "ochre" }]}
          label={`${money(total.cost_usd)} of ${money(budget)} spent; triage pauses when it is spent`}
        />
      )}
      {total.unpriced_responses > 0 && (
        <p className={styles.caveat}>
          <Icon name="info" size={13} />
          {total.unpriced_responses === 1
            ? "One answer had no known price, so the cost leaves it out."
            : `${total.unpriced_responses} answers had no known price, so the cost leaves them out.`}
        </p>
      )}
      <UsageChart usage={usage} />
      <UsageModels usage={usage} />
      <UsagePrices usage={usage} />
    </div>
  );
}
