/**
 * One tool's part of the profile as a row: its tile, its name and a glimpse of what it saw (or why
 * it did not answer). Opening it shows the whole output to read and copy; ports become chips.
 */
import { Link } from "react-router";
import { Collapse } from "../../ui/Collapse";
import { CopyButton } from "../../ui/CopyButton";
import { Icon } from "../../ui/icons";
import { Chip, RowButton } from "../../ui/kit";
import { StitchedTile } from "../../ui/Stitch";
import { glimpse, type Section } from "./profile";
import styles from "./Profile.module.css";

function Output({ section }: { section: Section }) {
  const text = section.output ?? "";
  if (section.title === "Listening ports") {
    const ports = text.split("\n").filter(Boolean);
    return (
      <div className={styles.chips}>
        {ports.map((p) => (
          <Chip key={p}>
            <code>{p}</code>
          </Chip>
        ))}
      </div>
    );
  }
  return (
    <pre className={styles.output} tabIndex={0} aria-label={`${section.label}, output`}>
      {text || "It answered with nothing."}
    </pre>
  );
}

/** One section row. */
export function ProfileSection({
  section,
  open,
  onToggle,
}: {
  section: Section;
  open: boolean;
  onToggle: () => void;
}) {
  const id = `profile-${section.title.replace(/\W+/g, "-")}`;
  const line = section.ok ? glimpse(section) : section.reason;
  return (
    <li className={styles.section} data-open={open || undefined}>
      <RowButton
        className={styles.sectionRow}
        aria-expanded={open}
        aria-controls={id}
        onClick={onToggle}
      >
        <StitchedTile
          tone={section.ok ? "soft" : "ochre"}
          label={section.ok ? "Answered" : "Did not answer"}
        >
          <Icon name={section.icon} size={18} />
        </StitchedTile>
        <span className={styles.sectionText}>
          <b>{section.label}</b>
          {line && <span className={section.ok ? styles.glimpse : styles.reason}>{line}</span>}
        </span>
        <Icon name="chevronDown" className={styles.chevron} />
      </RowButton>
      <div id={id}>
        <Collapse open={open}>
          <div className={styles.sectionBody}>
            {section.ok ? (
              <>
                <Output section={section} />
                <div className={styles.bodyActions}>
                  <CopyButton text={section.output ?? ""} label={`Copy ${section.label}`} />
                </div>
              </>
            ) : (
              <div className={styles.failed}>
                <p>{section.reason}</p>
                {section.fix && (
                  <Link className={styles.fixLink} to={`?tab=${section.fix.tab}`}>
                    {section.fix.label}
                    <Icon name="chevron" size={14} />
                  </Link>
                )}
              </div>
            )}
          </div>
        </Collapse>
      </div>
    </li>
  );
}
