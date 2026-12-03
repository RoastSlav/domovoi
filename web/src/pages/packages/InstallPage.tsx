/**
 * Installing or uninstalling a package, step by step: choose the hosts, review the hub's plan for
 * each, then approve with the package name and the password. The approved job opens on its own
 * page, which follows each host's progress.
 */
import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { Collapse } from "../../ui/Collapse";
import { Icon } from "../../ui/icons";
import { Panel } from "../../ui/kit";
import { LoadError, Loading } from "../../ui/states";
import { StitchedTile } from "../../ui/Stitch";
import { Stepper } from "../../ui/Stepper";
import { useHostList } from "../hosts/queries";
import { ConfirmStep } from "./ConfirmStep";
import { HostsStep, PlanStep } from "./InstallSteps";
import { packagePath, signerWord } from "./PackageTable";
import { usePackage, usePlan } from "./queries";
import styles from "./Packages.module.css";

const STEPS = ["Hosts", "Review the plan", "Approve", "Progress"] as const;

/** The install or uninstall flow for one package version. */
export function InstallPage({ kind }: { kind: "install" | "uninstall" }) {
  const { name = "", version = "" } = useParams();
  const navigate = useNavigate();
  const pkg = usePackage(name, version);
  const hosts = useHostList();
  const [step, setStep] = useState(0);
  const [chosen, setChosen] = useState<string[] | null>(null);
  const request = step >= 1 && chosen ? { kind, name, version, host_ids: chosen } : null;
  const plan = usePlan(request);

  if (pkg.isPending || hosts.isPending) return <Loading label="Loading the package" />;
  if (pkg.isError) return <LoadError error={pkg.error} onRetry={() => void pkg.refetch()} />;
  if (hosts.isError) return <LoadError error={hosts.error} onRetry={() => void hosts.refetch()} />;

  // Uninstalling starts with the hosts that have it; installing starts with none.
  const having = pkg.data.hosts.map((h) => h.host_id);
  const picked = chosen ?? (kind === "uninstall" ? having : []);
  const verb = kind === "install" ? "Install" : "Uninstall";

  return (
    <section className={styles.detail} aria-labelledby="flow-title">
      <Panel className={styles.header}>
        <Link to={packagePath(pkg.data)} className={styles.back}>
          <Icon name="back" />
          {name} {version}
        </Link>
        <div className={styles.identity}>
          <StitchedTile tone="soft" label={`${name} ${version}`}>
            <Icon name="packages" size={20} />
          </StitchedTile>
          <div className={styles.identityText}>
            <h1 id="flow-title" className={styles.title}>
              {verb} {name} <span className={styles.version}>{version}</span>
            </h1>
            <span className={styles.soft}>signed by {signerWord(pkg.data)}</span>
          </div>
        </div>
        <div className={styles.flowSteps}>
          <Stepper steps={STEPS} current={step} />
        </div>
      </Panel>
      <Panel className={styles.flowPanel}>
        <Collapse open>
          <div key={step} className={styles.swap}>
            {step === 0 && (
              <HostsStep
                kind={kind}
                hosts={hosts.data}
                having={having}
                picked={picked}
                onPick={setChosen}
                onNext={() => {
                  setChosen(picked);
                  setStep(1);
                }}
              />
            )}
            {step === 1 && (
              <PlanStep plan={plan} onBack={() => setStep(0)} onNext={() => setStep(2)} />
            )}
            {step === 2 && plan.data && (
              <ConfirmStep
                kind={kind}
                plan={plan.data}
                onBack={() => setStep(1)}
                onReplan={() => {
                  void plan.refetch();
                  setStep(1);
                }}
                onCreated={(id) => navigate(`/packages/jobs/${id}`)}
              />
            )}
          </div>
        </Collapse>
      </Panel>
    </section>
  );
}
