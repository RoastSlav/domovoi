/** What the model cost this calendar month, against the monthly budget when one is set. */
import { Meter } from "../../ui/Meter";
import { useSettingsState } from "./context";
import styles from "./Settings.module.css";

const tokens = (n: number) => n.toLocaleString("en-GB");

/** The month's usage line. */
export function Usage() {
  const { summary } = useSettingsState();
  const { tokens_in, tokens_out, cost_usd } = summary.usage;
  const budget = summary.triage.monthly_budget_usd ?? null;
  const share = budget ? cost_usd / budget : null;
  const tone = share === null ? "soft" : share >= 1 ? "red" : share >= 0.8 ? "ochre" : "sage";
  const spent = `$${cost_usd.toFixed(2)}`;
  return (
    <div className={styles.usage}>
      <p>
        This month (UTC): {tokens(tokens_in)} tokens in, {tokens(tokens_out)} out
        {cost_usd > 0 ? `, ${spent}` : ""}.
        {budget ? ` Budget $${budget.toFixed(2)}.` : " No monthly budget is set."}
      </p>
      {budget !== null && (
        <Meter
          fill={share}
          tone={tone}
          zones={[{ from: 0.8, to: 1, tone: "ochre" }]}
          label={`${spent} of $${budget.toFixed(2)} spent; warns at 80 %`}
        />
      )}
    </div>
  );
}
