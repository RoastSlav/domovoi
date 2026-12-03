/** The row of one thing that waits for the owner, used by Home's "Needs you" and Attention. */
import type { ReactNode } from "react";
import { Icon } from "../../ui/icons";
import { Panel, Tag } from "../../ui/kit";
import { ago, timeLeft } from "./format";
import type { AttentionItem } from "./items";
import { HOME_KINDS, KIND, severityLook } from "./tone";
import { Row } from "./Row";
import styles from "./Row.module.css";

/** A list of rows on a surface: level 2 when it holds what needs the owner. */
export function RowList({
  children,
  level = 1,
  label,
}: {
  children: ReactNode;
  level?: 1 | 2;
  label: string;
}) {
  return (
    <Panel as="ul" level={level} className={`${styles.list} stagger`} aria-label={label}>
      {children}
    </Panel>
  );
}

/** One attention item: its kind, where, why, since when, and the button that opens it. */
export function AttentionRow({ item, now }: { item: AttentionItem; now: number }) {
  const kind = KIND[item.kind];
  const tag = item.severity ? severityLook(item.severity) : kind.tag;
  const left = timeLeft(item.expiresAt, now);
  const expiresWord = item.kind === "question" ? "Carries on without you in" : "Expires in";
  const need = HOME_KINDS.has(item.kind);
  return (
    <Row
      need={need}
      kind={{ label: kind.label, icon: kind.icon, tone: need ? "red" : tag.tone }}
      host={item.host}
      title={item.title}
      action={{ label: kind.action, to: item.to, primary: kind.primary }}
      meta={
        <>
          <Tag tone={tag.tone} icon={tag.icon}>
            {tag.label}
          </Tag>
          <span>{item.why}</span>
          {left && (
            <span>
              <Icon name="clock" />
              {expiresWord} <b>{left}</b>
            </span>
          )}
          {item.since && (
            <span>
              <time dateTime={item.since}>{ago(item.since, now)}</time>
            </span>
          )}
        </>
      }
    />
  );
}
