/** The imported packages: name and version, who signed it, its size and when it came in. */
import { Link } from "react-router";
import type { Schemas } from "../../api/client";
import { Panel } from "../../ui/kit";
import { Time } from "../incidents/Time";
import type { Placed } from "./Installed";
import { bytes } from "./tone";
import list from "../../ui/listPage.module.css";
import styles from "./Packages.module.css";

type Package = Schemas["PackageDto"];

/** The signer's label from the hub's owner keys, or its key id. */
export function signerWord(p: { key_id?: string | null; signer_label?: string | null }): string {
  return p.signer_label || (p.key_id ? `key ${p.key_id}` : "unknown signer");
}

/** The link to a package's page. */
export function packagePath(p: { name: string; version: string }): string {
  return `/packages/${encodeURIComponent(p.name)}/${encodeURIComponent(p.version)}`;
}

/** The store's packages, newest import first, in a panel table. */
export function PackageTable({ items, placed }: { items: Package[]; placed: Placed[] }) {
  const where = (p: Package) =>
    placed
      .filter((x) => x.copy.name === p.name && x.copy.version === p.version)
      .map((x) => x.host.name);
  const sorted = [...items].sort((a, b) => b.imported_at.localeCompare(a.imported_at));
  return (
    <Panel className={list.tableWrap}>
      <table className={list.table} aria-label="Imported packages">
        <thead>
          <tr>
            <th scope="col">Package</th>
            <th scope="col">Signed by</th>
            <th scope="col" className={styles.sizeCol}>
              Size
            </th>
            <th scope="col">Imported</th>
          </tr>
        </thead>
        <tbody className="stagger">
          {sorted.map((p) => (
            <tr key={`${p.name}@${p.version}`} className={list.row} data-tone="soft">
              <td className={list.what}>
                <Link to={packagePath(p)} className={list.title}>
                  {p.name}
                </Link>
                <span className={list.where}>
                  version {p.version}
                  <span aria-hidden="true">&nbsp;·&nbsp;</span>
                  {where(p).length === 0 ? "not installed" : `on ${where(p).join(", ")}`}
                </span>
              </td>
              <td className={styles.signer}>
                <span className={styles.phoneLabel}>Signed by </span>
                {signerWord(p)}
              </td>
              <td className={styles.sizeCol}>
                <span className={styles.phoneLabel}>Size </span>
                {bytes(p.archive_size)}
              </td>
              <td className={list.seen}>
                <Time at={p.imported_at} />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </Panel>
  );
}
