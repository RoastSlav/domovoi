/**
 * The models a provider offers, as a list that folds open under the test buttons: a line saying
 * what it is, then one row per model with Use, or In use for the one the Model field holds. A
 * long list gets a filter. When the Model field is locked the rows only show, and say why.
 */
import { useState } from "react";
import { Icon } from "../../ui/icons";
import { RowButton } from "../../ui/kit";
import { currentAt, useSettingsState } from "./context";
import { lockedBy, originOf } from "./model";
import styles from "./Settings.module.css";

const FILTER_FROM = 8;
const STAGGERED = 8;

/** The list for the model field at `path`; `models` is what the provider answered. */
export function ModelList({ path, models }: { path: string; models: readonly string[] }) {
  const state = useSettingsState();
  const [filter, setFilter] = useState("");
  const current = currentAt(state, path);
  const lock = lockedBy(originOf(state.editable.fields, path));
  const where = lock === "file" ? "hub.toml" : "the environment";
  const shown = models.filter((m) => m.toLowerCase().includes(filter.trim().toLowerCase()));
  const count = models.length === 1 ? "one model" : `${models.length} models`;

  return (
    <div className={styles.models} aria-label="Models this provider offers" role="group">
      <p className={styles.modelsHead}>
        {models.length === 0
          ? "The provider answered, but offers no models."
          : lock
            ? `It offers ${count}. Model is set in ${where}, so change it there.`
            : `It offers ${count}. Pick one to use it; it is saved with the rest.`}
      </p>
      {models.length >= FILTER_FROM && (
        <span className={styles.box}>
          <Icon name="search" size={14} />
          <input
            aria-label="Filter the models"
            placeholder="Filter"
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
          />
        </span>
      )}
      {shown.length > 0 && (
        <ul className={styles.modelRows}>
          {shown.map((m, i) => {
            const inUse = m === current;
            return (
              <li key={m} style={{ animationDelay: `${Math.min(i, STAGGERED) * 30}ms` }}>
                <RowButton
                  className={styles.modelRow}
                  data-current={inUse || undefined}
                  aria-pressed={inUse}
                  disabledReason={lock ? `Model is set in ${where}.` : undefined}
                  onClick={() => state.set(path, m)}
                >
                  <span className={styles.modelName}>{m}</span>
                  <span className={styles.modelVerb}>
                    {inUse ? (
                      <>
                        <Icon name="ok" size={14} /> In use
                      </>
                    ) : lock ? null : (
                      "Use"
                    )}
                  </span>
                </RowButton>
              </li>
            );
          })}
        </ul>
      )}
      {models.length > 0 && shown.length === 0 && (
        <p className={styles.modelsHead}>No model matches “{filter.trim()}”.</p>
      )}
    </div>
  );
}
