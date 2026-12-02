/**
 * The store's room and keys on one line: space used against the limit, how many packages, the
 * largest archive it takes, and the owner keys the hub checks signatures with (set in hub.toml).
 */
import type { Schemas } from "../../api/client";
import { Meter } from "../../ui/Meter";
import { bytes } from "./tone";
import styles from "./Packages.module.css";

/** The store line above the package list. */
export function StoreLine({ status }: { status: Schemas["PackagesStatusDto"] }) {
  const max = status.max_store_bytes;
  const used = status.used_store_bytes;
  const share = max > 0 ? used / max : 0;
  const tone = share >= 0.95 ? "red" : share >= 0.8 ? "ochre" : "sage";
  const keys = status.owner_keys;
  return (
    <div className={styles.store}>
      <div className={styles.storeMeter}>
        <span>
          <b>{bytes(used)}</b> of {bytes(max)} used
        </span>
        <Meter
          fill={share}
          tone={tone}
          zones={[
            { from: 0.8, to: 0.95, tone: "ochre" },
            { from: 0.95, to: 1, tone: "red" },
          ]}
          label={`${bytes(used)} of ${bytes(max)} used; ${Math.round(share * 100)} %`}
        />
      </div>
      <dl className={styles.storeFacts}>
        <div>
          <dt>Packages</dt>
          <dd>{status.artifact_count}</dd>
        </div>
        <div>
          <dt>Largest archive</dt>
          <dd>{bytes(status.max_artifact_bytes)}</dd>
        </div>
        <div>
          <dt>Owner keys</dt>
          <dd>
            {keys.length === 0
              ? "None: add one in hub.toml to import"
              : keys.map((k) => k.label || k.id).join(", ")}
            {status.revoked.length > 0 && (
              <span className={styles.soft}> · {status.revoked.length} revoked</span>
            )}
          </dd>
        </div>
      </dl>
    </div>
  );
}
