/** The top of a package: what it is, who signed it, and Install, Uninstall and Delete. */
import { Link, useNavigate } from "react-router";
import type { Schemas } from "../../api/client";
import { CopyButton } from "../../ui/CopyButton";
import { Hanging } from "../../ui/Hanging";
import { Icon } from "../../ui/icons";
import { Button, Panel, Tag } from "../../ui/kit";
import { StitchedTile } from "../../ui/Stitch";
import { describeError } from "../../ui/states";
import { Time } from "../incidents/Time";
import { packagePath, signerWord } from "./PackageTable";
import { usePackageCommands } from "./queries";
import { bytes, shortHash } from "./tone";
import styles from "./Packages.module.css";

type Detail = Schemas["PackageDetailDto"];

/** The header panel. */
export function PackageHeader({ pkg, packagesOn }: { pkg: Detail; packagesOn: boolean }) {
  const navigate = useNavigate();
  const { remove } = usePackageCommands();
  const ready = pkg.file_status === "ready";
  const off = packagesOn ? undefined : "Packages are switched off on this hub (Settings).";
  const flow = (kind: "install" | "uninstall") => `${packagePath(pkg)}/${kind}`;

  return (
    <Panel as="section" className={styles.header} aria-labelledby="package-title">
      <Link to="/packages" className={styles.back}>
        <Icon name="back" />
        Packages
      </Link>
      <div className={styles.identity}>
        <StitchedTile tone={ready ? "soft" : "red"} label={`${pkg.name} ${pkg.version}`}>
          <Icon name="packages" size={20} />
        </StitchedTile>
        <div className={styles.identityText}>
          <h1 id="package-title" className={styles.title}>
            {pkg.name} <span className={styles.version}>{pkg.version}</span>
          </h1>
          <div className={styles.statusLine}>
            {ready ? (
              <Tag tone="sage" icon="verified">
                Signature checked
              </Tag>
            ) : (
              <Tag tone="red" icon="alert">
                Archive missing: import it again
              </Tag>
            )}
            <span className={styles.soft}>signed by {signerWord(pkg)}</span>
          </div>
        </div>
      </div>
      <dl className={styles.facts}>
        <div>
          <dt>Size</dt>
          <dd>{bytes(pkg.archive_size)}</dd>
        </div>
        <div>
          <dt>Imported</dt>
          <dd>
            <Time at={pkg.imported_at} />
          </dd>
        </div>
        <div>
          <dt>Key</dt>
          <dd className={styles.mono}>{pkg.key_id}</dd>
        </div>
        <div>
          <dt>Archive SHA-256</dt>
          <dd className={styles.hashLine}>
            <code>{shortHash(pkg.archive_sha256)}</code>
            <CopyButton text={pkg.archive_sha256} label="Copy the archive digest" variant="link" />
          </dd>
        </div>
      </dl>
      <div className={styles.controlRow}>
        <Button
          variant="primary"
          icon="download"
          onClick={() => navigate(flow("install"))}
          disabledReason={off ?? (ready ? undefined : "Import the archive again first.")}
        >
          Install on hosts…
        </Button>
        <Button
          icon="close"
          onClick={() => navigate(flow("uninstall"))}
          disabledReason={
            off ?? (pkg.hosts.length === 0 ? "No host is known to have it." : undefined)
          }
        >
          Uninstall from hosts…
        </Button>
        <Hanging
          label="Delete from the store…"
          icon="trash"
          danger
          align="left"
          cardLabel="Confirm delete"
          disabledReason={off}
        >
          {(close) => (
            <>
              <p className={styles.hangTitle}>
                Delete {pkg.name} {pkg.version} from the store?
              </p>
              <p className={styles.soft}>
                Hosts that have it keep their copy. Installing it again needs a new import.
              </p>
              <div className={styles.hangActions}>
                <Button variant="link" onClick={close}>
                  Keep it
                </Button>
                <Button
                  variant="danger"
                  icon="trash"
                  onClick={() =>
                    remove.mutate(
                      { name: pkg.name, version: pkg.version },
                      { onSuccess: () => navigate("/packages") },
                    )
                  }
                  disabledReason={remove.isPending ? "Deleting…" : undefined}
                >
                  Delete
                </Button>
              </div>
              {remove.isError && (
                <p className={styles.bad} role="alert">
                  {describeError(remove.error)}
                </p>
              )}
            </>
          )}
        </Hanging>
      </div>
    </Panel>
  );
}
