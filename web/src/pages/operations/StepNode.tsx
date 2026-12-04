/** One step of the operation graph: a raised card in its outcome's colour, opened by click or key. */
import type { KeyboardEvent } from "react";
import { localizeTimes } from "../../ui/localTimes";
import { Icon } from "../../ui/icons";
import { StitchRhombus } from "../../ui/Stitch";
import { NODE_H, NODE_W, type PlacedStep } from "./graphLayout";
import { phaseWord, stepKindLook, stepLook, stepOpen } from "./tone";
import styles from "./StepGraph.module.css";

function clip(text: string, max: number): string {
  return text.length > max ? `${text.slice(0, max - 1)}…` : text;
}

/** A step as a node of the graph. */
export function Node({
  placed,
  selected,
  onSelect,
  onKey,
  register,
  onHover,
  dim,
}: {
  placed: PlacedStep;
  dim: boolean;
  selected: boolean;
  onSelect: () => void;
  onKey: (event: KeyboardEvent<SVGGElement>) => void;
  register: (el: SVGGElement | null) => void;
  onHover: (on: boolean) => void;
}) {
  const { step } = placed;
  const kind = stepKindLook(step.kind);
  const outcome = stepLook(step);
  const open = stepOpen(step.outcome);
  const summary = step.summary ? localizeTimes(step.summary) : "";
  const line = summary ? `${outcome.label} · ${summary}` : outcome.label;
  return (
    <g
      ref={register}
      className={`${styles.node} ${styles[outcome.tone]} ${selected ? styles.selected : ""} ${
        dim ? styles.dim : ""
      }`}
      transform={`translate(${placed.x} ${placed.y})`}
      role="button"
      tabIndex={0}
      aria-pressed={selected}
      aria-label={`${kind.label}, ${phaseWord(step.phase)}: ${outcome.label}${summary ? `, ${summary}` : ""}`}
      onClick={onSelect}
      onKeyDown={onKey}
      onPointerEnter={() => onHover(true)}
      onPointerLeave={() => onHover(false)}
      onFocus={() => onHover(true)}
      onBlur={() => onHover(false)}
    >
      <rect className={styles.box} width={NODE_W} height={NODE_H} rx="8" />
      <rect className={styles.ring} x="0.5" y="0.5" width={NODE_W - 1} height={NODE_H - 1} rx="8" />
      <rect className={styles.stripe} x="0" y="12" width="3" height={NODE_H - 24} rx="1.5" />
      <g className={styles.icon} transform="translate(12 12)">
        <Icon name={kind.icon} size={16} />
      </g>
      <text className={styles.kind} x="36" y="24">
        {clip(kind.label, 20)}
      </text>
      <text className={styles.line} x="12" y="44">
        {clip(line, 27)}
      </text>
      {open && (
        <g className={styles.live} transform={`translate(${NODE_W - 20} 9)`}>
          <StitchRhombus size={10} />
        </g>
      )}
    </g>
  );
}
