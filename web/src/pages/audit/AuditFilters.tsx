/**
 * The audit filters: words, who, area, host and when. They live in the address, so a view can
 * be linked ("what Domovoi did on nas this week"). Typing waits a moment before it asks the hub,
 * so a word is asked for once, not once per letter.
 */
import { useEffect, useState } from "react";
import type { Schemas } from "../../api/client";
import { SearchField, Select, type Option } from "../../ui/fields";
import { Button } from "../../ui/kit";
import { everyHost, hostOption } from "../hosts/options";
import { filtered, NO_FILTER, type AuditFilter, type Span } from "./queries";
import { GROUPS } from "./words";
import list from "../../ui/listPage.module.css";
import styles from "./Audit.module.css";

const WHO: Option<AuditFilter["who"]>[] = [
  { value: "", label: "Anyone", icon: "audit" },
  { value: "person", label: "You", icon: "personCheck" },
  { value: "chat", label: "You, in chat", icon: "send" },
  { value: "domovoi", label: "Domovoi", icon: "operatorNav" },
];

const AREAS: Option<string>[] = [
  { value: "", label: "Everything", icon: "audit" },
  ...GROUPS.map((g) => ({ value: g.key, label: g.label, icon: g.icon })),
];

const SPANS: Option<Span>[] = [
  { value: "", label: "Any time", icon: "clock" },
  { value: "today", label: "Today", icon: "clock" },
  { value: "7d", label: "Last 7 days", icon: "clock" },
  { value: "30d", label: "Last 30 days", icon: "clock" },
];

/** Waits this long after the last key before searching. */
const TYPING_MS = 300;

/** The filter row. `hosts` gives the Host choices; `onChange` gets the whole new filter. */
export function AuditFilters({
  filter,
  hosts,
  onChange,
}: {
  filter: AuditFilter;
  hosts: readonly Schemas["HostDto"][];
  onChange: (next: AuditFilter) => void;
}) {
  const [words, setWords] = useState(filter.q);
  // The address changed from outside (back, a link, Clear): show its words.
  const [seen, setSeen] = useState(filter.q);
  if (filter.q !== seen) {
    setSeen(filter.q);
    setWords(filter.q);
  }
  useEffect(() => {
    if (words === filter.q) return;
    const wait = window.setTimeout(() => onChange({ ...filter, q: words }), TYPING_MS);
    return () => window.clearTimeout(wait);
  }, [words, filter, onChange]);

  const known = hosts.some((h) => h.name === filter.host);
  const hostChoices = [
    everyHost(""),
    ...hosts.map((h) => hostOption(h)),
    ...(filter.host && !known
      ? [{ value: filter.host, label: filter.host, icon: "question" as const }]
      : []),
  ];
  const any = filtered(filter) || words.trim() !== "";

  return (
    <div className={`${list.filters} ${styles.filters}`} role="search">
      <SearchField
        label="Search the record"
        value={words}
        placeholder="Search: nginx, restart, a reason…"
        onChange={setWords}
      />
      <Select
        label="Who"
        value={filter.who}
        options={WHO}
        onChange={(who) => onChange({ ...filter, who })}
      />
      <Select
        label="Area"
        value={filter.group}
        options={AREAS}
        onChange={(group) => onChange({ ...filter, group })}
      />
      <Select
        label="Host"
        value={filter.host}
        options={hostChoices}
        onChange={(host) => onChange({ ...filter, host })}
      />
      <Select
        label="When"
        value={filter.span}
        options={SPANS}
        onChange={(span) => onChange({ ...filter, span })}
      />
      <span className={styles.clear} data-hidden={any ? undefined : ""}>
        <Button
          variant="link"
          icon="close"
          tabIndex={any ? undefined : -1}
          aria-hidden={any ? undefined : true}
          onClick={() => {
            setWords("");
            onChange(NO_FILTER);
          }}
        >
          Clear filters
        </Button>
      </span>
    </div>
  );
}
