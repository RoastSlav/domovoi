/** The first two steps of adding a host: its name, and where its agent will run. */
import type { FormEvent } from "react";
import type { Schemas } from "../../api/client";
import { Icon, type IconName } from "../../ui/icons";
import { Button, RowButton } from "../../ui/kit";
import type { Place } from "./enroll";
import { nameProblem } from "./tone";
import styles from "./AddHost.module.css";

/** Step 1: the host's name, checked as it is typed, with a warning when it re-enrolls. */
export function NameStep({
  name,
  onName,
  existing,
  onNext,
}: {
  name: string;
  onName: (name: string) => void;
  existing: Schemas["HostDto"] | undefined;
  onNext: () => void;
}) {
  const problem = nameProblem(name);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!problem) onNext();
  };
  return (
    <form onSubmit={submit} className={styles.step} aria-labelledby="step-name">
      <h2 id="step-name" className={styles.stepTitle}>
        What is this machine called?
      </h2>
      <div className={styles.field}>
        <label htmlFor="host-name">Host name</label>
        <input
          id="host-name"
          value={name}
          autoFocus
          autoComplete="off"
          spellCheck={false}
          maxLength={63}
          aria-describedby="name-hint"
          onChange={(e) => onName(e.target.value.toLowerCase())}
        />
        <small id="name-hint">
          {name && problem
            ? problem
            : "Lower-case letters, digits and dashes, such as nas or pi-garage. It cannot be changed later."}
        </small>
      </div>
      {existing?.agent_enrolled && (
        <p className={styles.warning} role="note">
          <Icon name="alert" />
          <span>
            <b>{existing.name}</b> already has an agent. Enrolling again replaces it and revokes the
            current one; its history, incidents and notes stay.
          </span>
        </p>
      )}
      {existing && !existing.agent_enrolled && (
        <p className={styles.note}>
          {existing.name} is already known to the hub without an agent; this gives it one.
        </p>
      )}
      <div className={styles.actions}>
        <Button type="submit" variant="primary" disabledReason={problem}>
          Next
        </Button>
      </div>
    </form>
  );
}

const PLACES: Array<{ id: Place; icon: IconName; title: string; text: string }> = [
  {
    id: "fresh",
    icon: "hostServer",
    title: "A Linux machine without Domovoi",
    text: "One command installs the agent, enrolls it and starts it. x86-64 or 64-bit ARM.",
  },
  {
    id: "installed",
    icon: "hosts",
    title: "Domovoi is already installed there",
    text: "For a reinstalled host, or one you set up by hand.",
  },
  {
    id: "container",
    icon: "hostContainer",
    title: "In a container, such as on a NAS",
    text: "Runs the agent with Docker Compose next to a socket proxy.",
  },
];

/** Step 2: where the agent runs, which decides the commands. */
export function PlaceStep({
  place,
  onPlace,
  onBack,
  onNext,
  pending,
}: {
  place: Place;
  onPlace: (place: Place) => void;
  onBack: () => void;
  onNext: () => void;
  pending: boolean;
}) {
  return (
    <div className={styles.step} role="group" aria-labelledby="step-place">
      <h2 id="step-place" className={styles.stepTitle}>
        Where will the agent run?
      </h2>
      <div className={styles.places} role="radiogroup" aria-labelledby="step-place">
        {PLACES.map((p) => (
          <RowButton
            key={p.id}
            role="radio"
            aria-checked={place === p.id}
            className={styles.place}
            onClick={() => onPlace(p.id)}
          >
            <Icon name={p.icon} size={22} />
            <span>
              <b>{p.title}</b>
              <small>{p.text}</small>
            </span>
          </RowButton>
        ))}
      </div>
      <div className={styles.actions}>
        <Button
          variant="primary"
          onClick={onNext}
          disabledReason={pending ? "Making the command…" : undefined}
        >
          Make the command
        </Button>
        <Button variant="link" onClick={onBack}>
          Back
        </Button>
      </div>
      <p className={styles.note}>
        Making the command registers the host and creates a one-time code, valid for 15 minutes.
      </p>
    </div>
  );
}
