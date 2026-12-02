/**
 * Telling Domovoi something: a fact about a host, a container, a service or a named thing; a
 * link between two of them; or a new named thing. One form, switched by what is being said; the
 * fields glide when the choice changes. The password is asked only for a safety fact.
 */
import { useId, useState } from "react";
import type { Schemas } from "../../api/client";
import { Collapse } from "../../ui/Collapse";
import { Segmented, Select } from "../../ui/fields";
import { Button } from "../../ui/kit";
import { RowError } from "./FoldRow";
import {
  aboutKind,
  aboutOptions,
  EMPTY_VALUE,
  subjectOf,
  valueMissing,
  valueOf,
  ValueFields,
  type About,
} from "./FactFields";
import { useKnowledgeCommands } from "./queries";
import { needsPassword, PREDICATES, RELATION_VERBS } from "./words";
import styles from "./Knowledge.module.css";

type Mode = "fact" | "link" | "thing";

/** The form; `hostId` preselects a host, `onDone` closes it after a success. */
export function StateForm({
  hosts,
  entities,
  hostId,
  onDone,
  onSaved,
}: {
  hosts: Schemas["HostDto"][];
  entities: Schemas["EntityDto"][];
  hostId?: string;
  onDone: () => void;
  /** What was saved, in words, for the page to show where the form closed (null clears it). */
  onSaved?: (said: string | null) => void;
}) {
  const id = useId();
  const cmd = useKnowledgeCommands();
  const [mode, setMode] = useState<Mode>("fact");
  const first = hostId ?? hosts[0]?.id ?? "";
  const [about, setAbout] = useState<About>(first ? `host:${first}` : "");
  const [name, setName] = useState("");
  const [predicate, setPredicate] = useState("role");
  const [value, setValue] = useState(EMPTY_VALUE);
  const [password, setPassword] = useState("");
  const [to, setTo] = useState("");
  const [kind, setKind] = useState("depends_on");
  const [thing, setThing] = useState({ kind: "service", name: "" });

  const abouts = aboutOptions(hosts, entities);
  const subjects = abouts.filter((o) => !o.value.includes("@"));
  const subjectKind = aboutKind(about);
  const named = subjectKind === "container" || subjectKind === "unit";
  const predicates = Object.entries(PREDICATES)
    .filter(([, p]) => !p.observed && p.on.includes(subjectKind))
    .map(([value, p]) => ({ value, label: p.label }));
  const chosen = predicates.some((p) => p.value === predicate) ? predicate : "role";
  const pw = needsPassword(chosen);
  const subject = subjectOf(about, name);

  const missing =
    mode === "thing"
      ? thing.name.trim() && /^[a-z0-9-]{1,32}$/.test(thing.kind)
        ? undefined
        : "Give it a name and a short lowercase kind, such as share."
      : named && !name.trim()
        ? `Name the ${subjectKind === "unit" ? "service" : "container"}.`
        : mode === "link"
          ? to
            ? undefined
            : "Choose what it links to."
          : (valueMissing(chosen, value) ?? (pw && !password ? "Enter your password." : undefined));

  const pending = cmd.assert.isPending || cmd.link.isPending || cmd.name.isPending;
  const label = (v: string) => abouts.find((o) => o.value === v)?.label ?? "it";
  const said =
    mode === "fact"
      ? `Saved: ${PREDICATES[chosen]?.label ?? chosen} for ${named ? name.trim() : label(about)}.`
      : mode === "link"
        ? `Linked: ${named ? name.trim() : label(about)} ${RELATION_VERBS[kind]} ${label(to)}.`
        : `Named: ${thing.name.trim()}.`;
  const done = {
    onSuccess: () => {
      onSaved?.(said);
      onDone();
    },
  };
  const send = () => {
    onSaved?.(null);
    if (mode === "fact") {
      cmd.assert.mutate(
        {
          subject,
          predicate: chosen,
          value: valueOf(chosen, value),
          password: pw ? password : null,
        },
        done,
      );
    } else if (mode === "link") {
      cmd.link.mutate({ from: subject, kind, to }, done);
    } else {
      cmd.name.mutate({ kind: thing.kind, name: thing.name.trim() }, done);
    }
  };

  return (
    <form
      className={styles.form}
      aria-label="Tell Domovoi something"
      onSubmit={(e) => {
        e.preventDefault();
        if (!missing) send();
      }}
    >
      <Segmented
        label="What to say"
        value={mode}
        onChange={setMode}
        options={[
          { value: "fact", label: "A fact" },
          { value: "link", label: "A link" },
          { value: "thing", label: "A named thing" },
        ]}
      />
      <Collapse open>
        {mode === "thing" ? (
          <div className={styles.formRow}>
            <div className={styles.field}>
              <label htmlFor={`${id}-tname`}>Name</label>
              <input
                id={`${id}-tname`}
                value={thing.name}
                placeholder="Photos share"
                onChange={(e) => setThing({ ...thing, name: e.target.value })}
              />
            </div>
            <div className={styles.field}>
              <label htmlFor={`${id}-tkind`}>Kind</label>
              <input
                id={`${id}-tkind`}
                value={thing.kind}
                aria-describedby={`${id}-tkind-hint`}
                onChange={(e) => setThing({ ...thing, kind: e.target.value })}
              />
              <small id={`${id}-tkind-hint`}>One lowercase word: service, share, bucket…</small>
            </div>
          </div>
        ) : (
          <div className={styles.formRow}>
            <Select
              label={mode === "link" ? "From" : "About"}
              layout="form"
              value={about}
              onChange={setAbout}
              options={abouts}
            />
            {named && (
              <div className={styles.field}>
                <label htmlFor={`${id}-name`}>
                  {subjectKind === "unit" ? "Service name" : "Container name"}
                </label>
                <input
                  id={`${id}-name`}
                  value={name}
                  placeholder={subjectKind === "unit" ? "caddy.service" : "immich-server"}
                  onChange={(e) => setName(e.target.value)}
                />
              </div>
            )}
            {mode === "fact" ? (
              <>
                <Select
                  label="Fact"
                  layout="form"
                  value={chosen}
                  onChange={(p) => {
                    setPredicate(p);
                    setValue(EMPTY_VALUE);
                  }}
                  options={predicates}
                />
                <ValueFields
                  predicate={chosen}
                  value={value}
                  onChange={setValue}
                  subjects={subjects.filter((s) => s.value !== subject)}
                />
              </>
            ) : (
              <>
                <Select
                  label="Link"
                  layout="form"
                  value={kind}
                  onChange={setKind}
                  options={Object.entries(RELATION_VERBS).map(([value, label]) => ({
                    value,
                    label,
                  }))}
                />
                <Select
                  label="To"
                  layout="form"
                  value={to}
                  onChange={setTo}
                  options={[{ value: "", label: "Choose…" }, ...subjects]}
                />
              </>
            )}
          </div>
        )}
        {mode === "fact" && pw && (
          <div className={`${styles.field} ${styles.password}`}>
            <label htmlFor={`${id}-pw`}>Your password</label>
            <input
              id={`${id}-pw`}
              type="password"
              autoComplete="current-password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
            />
            <small>Containment trusts this fact, so stating it needs your password.</small>
          </div>
        )}
        <p className={styles.soft}>{mode === "fact" ? PREDICATES[chosen]?.hint : null}</p>
      </Collapse>
      <div className={styles.formBar}>
        <span className={styles.soft}>Domovoi treats what you say here as your word.</span>
        <Button variant="link" onClick={onDone}>
          Cancel
        </Button>
        <Button type="submit" variant="primary" disabledReason={pending ? "Saving…" : missing}>
          Save
        </Button>
      </div>
      <RowError of={cmd.assert} />
      <RowError of={cmd.link} />
      <RowError of={cmd.name} />
    </form>
  );
}
