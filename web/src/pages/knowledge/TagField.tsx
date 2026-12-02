/**
 * Tags as chips. Enter or a comma adds what was typed, Backspace in an empty field takes the last
 * back, each chip has its own remove. The tags already used on other notes are offered under the
 * field (the most used first, narrowed as one types), so "Power" does not appear beside "power":
 * a typed tag that matches one in use, whatever its case, takes that tag's spelling, and new tags
 * are kept in lowercase.
 */
import { useId, useState } from "react";
import { Icon } from "../../ui/icons";
import { RowButton } from "../../ui/kit";
import styles from "./Tags.module.css";

/** How many tags in use are offered at once. */
const OFFERED = 10;

/** A typed tag in its stored form: the spelling already in use, else lowercase. */
export function tagFor(typed: string, known: readonly string[]): string | null {
  const t = typed.trim().replace(/\s+/g, " ");
  if (!t) return null;
  return known.find((k) => k.toLowerCase() === t.toLowerCase()) ?? t.toLowerCase();
}

/** The field. `known` holds the tags in use, most used first. */
export function TagField({
  label,
  tags,
  known,
  onChange,
}: {
  label: string;
  tags: string[];
  known: readonly string[];
  onChange: (tags: string[]) => void;
}) {
  const id = useId();
  const [typed, setTyped] = useState("");
  const [everyTag, setEveryTag] = useState(false);
  const has = (t: string) => tags.some((x) => x.toLowerCase() === t.toLowerCase());
  const add = (raw: string) => {
    const tag = tagFor(raw, known);
    if (tag && !has(tag)) onChange([...tags, tag]);
    setTyped("");
  };
  const words = typed.trim().toLowerCase();
  const matching = known.filter((k) => !has(k) && (!words || k.toLowerCase().includes(words)));
  const offered = everyTag ? matching : matching.slice(0, OFFERED);
  const hidden = matching.length - offered.length;

  return (
    <div className={styles.field}>
      <label htmlFor={id} className={styles.label}>
        {label}
      </label>
      <div className={styles.box}>
        <ul className={styles.chips} aria-label="Tags on this note">
          {tags.map((t) => (
            <li key={t} className={styles.chip}>
              {t}
              <RowButton
                className={styles.remove}
                aria-label={`Remove the tag ${t}`}
                onClick={() => onChange(tags.filter((x) => x !== t))}
              >
                <Icon name="close" size={12} />
              </RowButton>
            </li>
          ))}
        </ul>
        <input
          id={id}
          value={typed}
          placeholder={tags.length ? "Add another" : "Add a tag"}
          aria-describedby={`${id}-hint`}
          onChange={(e) => {
            const v = e.target.value;
            if (v.includes(",")) {
              for (const part of v.split(",").slice(0, -1)) add(part);
              setTyped(v.split(",").at(-1) ?? "");
            } else setTyped(v);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              add(typed);
            } else if (e.key === "Backspace" && !typed && tags.length) {
              onChange(tags.slice(0, -1));
            }
          }}
          onBlur={() => add(typed)}
        />
      </div>
      <small id={`${id}-hint`} className={styles.hint}>
        Enter or a comma adds a tag.
      </small>
      {offered.length > 0 && (
        <div className={styles.offered}>
          <span className={styles.hint}>{words ? "Matching tags in use" : "Tags in use"}</span>
          <ul className={styles.chips}>
            {offered.map((k) => (
              <li key={k}>
                <RowButton className={styles.offer} onClick={() => add(k)}>
                  <Icon name="check" size={12} />
                  {k}
                </RowButton>
              </li>
            ))}
            {hidden > 0 && (
              <li>
                <RowButton className={styles.showAll} onClick={() => setEveryTag(true)}>
                  +{hidden} more
                </RowButton>
              </li>
            )}
          </ul>
        </div>
      )}
    </div>
  );
}
