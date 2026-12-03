/**
 * Adding a host, step by step: name it, say where its agent runs, run the commands, and watch it
 * connect. `?host=<name>` starts with a name filled in, for re-enrolling a host.
 */
import { useCallback, useState } from "react";
import { Link, useSearchParams } from "react-router";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Icon } from "../../ui/icons";
import { Panel } from "../../ui/kit";
import { StitchRhombus } from "../../ui/Stitch";
import { describeError } from "../../ui/states";
import { NameStep, PlaceStep } from "./AddHostSteps";
import { EnrollStep } from "./EnrollStep";
import type { Place } from "./enroll";
import { useHostCommands, useHostList } from "./queries";
import styles from "./AddHost.module.css";

const STEPS = ["Name", "Where it runs", "Run the command", "Connected"] as const;

/** The numbered steps, with the current one marked and the finished ones ticked. */
function Stepper({ current }: { current: number }) {
  return (
    <ol className={styles.stepper} aria-label="Steps">
      {STEPS.map((label, i) => (
        <li
          key={label}
          className={i < current ? styles.done : i === current ? styles.current : undefined}
          aria-current={i === current ? "step" : undefined}
        >
          <span className={styles.marker} aria-hidden="true">
            {i < current ? (
              <Icon name="check" size={13} />
            ) : i === current ? (
              <StitchRhombus size={10} />
            ) : (
              i + 1
            )}
          </span>
          {label}
        </li>
      ))}
    </ol>
  );
}

/** The Add host page. */
export function AddHostPage() {
  const [params] = useSearchParams();
  const [name, setName] = useState(params.get("host") ?? "");
  const [place, setPlace] = useState<Place>("fresh");
  const [step, setStep] = useState(0);
  const [invite, setInvite] = useState<{ dto: Schemas["InviteDto"]; at: number } | null>(null);
  const [arrived, setArrived] = useState(false);
  const markArrived = useCallback(() => setArrived(true), []);
  const hosts = useHostList();
  const { invite: create } = useHostCommands(name);
  const existing = hosts.data?.find((h) => h.name === name);

  const makeCode = () =>
    create.mutate(name, {
      onSuccess: (dto) => {
        setInvite({ dto, at: Date.now() });
        setStep(2);
      },
    });
  const restart = () => {
    setName("");
    setInvite(null);
    setArrived(false);
    create.reset();
    setStep(0);
  };

  return (
    <section className={styles.page} aria-labelledby="add-host-title">
      <Link to="/hosts" className={styles.back}>
        <Icon name="back" />
        Hosts
      </Link>
      <h1 id="add-host-title" className={styles.title}>
        Add a host
      </h1>
      <Stepper current={arrived ? STEPS.length : step} />
      <Panel className={styles.panel}>
        {/* Each step swaps in place; the panel glides to the new height. */}
        <Collapse open>
          <div key={step} className={styles.swap}>
            {step === 0 && (
              <NameStep
                name={name}
                onName={setName}
                existing={existing}
                onNext={() => setStep(1)}
              />
            )}
            {step === 1 && (
              <PlaceStep
                place={place}
                onPlace={setPlace}
                onBack={() => setStep(0)}
                onNext={makeCode}
                pending={create.isPending}
              />
            )}
            {step === 2 && invite && (
              <EnrollStep
                invite={invite.dto}
                createdAt={invite.at}
                name={name}
                place={place}
                onNewCode={makeCode}
                onAnother={restart}
                onArrived={markArrived}
                pending={create.isPending}
              />
            )}
          </div>
        </Collapse>
        {create.isError && (
          <p className={styles.error} role="alert">
            <Icon name="alert" />
            {describeError(create.error)}
          </p>
        )}
      </Panel>
    </section>
  );
}
