/**
 * The operation as a graph: cycles as bands, phases as columns, steps as stitched nodes and the
 * trace's links as threads. A node opens its step beside the graph; arrow keys walk the steps
 * in order. Pan by dragging, zoom with the buttons, and Fit brings the whole graph back.
 */
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import type { Schemas } from "../../api/client";
import { Icon } from "../../ui/icons";
import { Button } from "../../ui/kit";
import { StitchRhombus } from "../../ui/Stitch";
import { NODE_H, NODE_W, layoutTrace, type PlacedStep } from "./graphLayout";
import { linkWords, stepLook, phaseWord, stepKindLook, stepOpen } from "./tone";
import { useViewport } from "./useViewport";
import styles from "./StepGraph.module.css";

type Trace = Schemas["OperationTraceDto"];

const LINK_KINDS = ["depends_on", "caused_by", "verifies", "retry_of", "answers", "parent"];

function clip(text: string, max: number): string {
  return text.length > max ? `${text.slice(0, max - 1)}…` : text;
}

function Node({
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
  const line = step.summary ? `${outcome.label} · ${step.summary}` : outcome.label;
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
      aria-label={`${kind.label}, ${phaseWord(step.phase)}: ${outcome.label}${step.summary ? `, ${step.summary}` : ""}`}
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

/** The graph of `trace`, with `selected` raised; `current` is followed while `follow` is on. */
export function StepGraph({
  trace,
  selected,
  onSelect,
  current,
  follow,
}: {
  trace: Trace;
  selected: string | null;
  onSelect: (id: string) => void;
  current: string | undefined;
  follow: boolean;
}) {
  const layout = useMemo(() => layoutTrace(trace.steps, trace.edges), [trace]);
  const viewHeight = Math.min(Math.max(layout.height + 32, 240), 520);
  const { box, view, dragging, fit, zoomBy, reveal, handlers, wasDrag } = useViewport(
    layout.width,
    layout.height,
    viewHeight,
  );
  const nodes = useRef(new Map<string, SVGGElement>());
  // The step under the pointer or focus, else the opened one: its threads light up, the rest fade.
  const [hovered, setHovered] = useState<string | null>(null);
  const lit = hovered ?? selected;
  const touches = (l: { from: string; to: string }) => l.from === lit || l.to === lit;
  const litLinks = lit ? layout.links.filter(touches) : [];
  const litNodes = new Set(litLinks.flatMap((l) => [l.from, l.to]));
  const order = layout.nodes
    .slice()
    .sort((a, b) => trace.steps.indexOf(a.step) - trace.steps.indexOf(b.step));

  useEffect(() => {
    if (!follow || !current) return;
    const placed = layout.nodes.find((n) => n.step.id === current);
    if (placed) reveal(placed.x, placed.y, NODE_W, NODE_H);
  }, [follow, current, layout, reveal]);

  const onKey = (index: number) => (event: KeyboardEvent<SVGGElement>) => {
    const step = order[index]?.step;
    if (!step) return;
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      onSelect(step.id);
      return;
    }
    const delta =
      event.key === "ArrowRight" || event.key === "ArrowDown"
        ? 1
        : event.key === "ArrowLeft" || event.key === "ArrowUp"
          ? -1
          : 0;
    const next = order[index + delta];
    if (delta && next) {
      event.preventDefault();
      nodes.current.get(next.step.id)?.focus();
      reveal(next.x, next.y, NODE_W, NODE_H);
    }
  };

  const kinds = LINK_KINDS.filter((k) => layout.links.some((l) => l.kind === k));

  return (
    <div className={styles.wrap}>
      <div
        ref={box}
        className={`${styles.viewport} ${dragging ? styles.dragging : ""}`}
        {...handlers}
      >
        <svg
          className={styles.svg}
          height={viewHeight}
          role="group"
          aria-label="The operation's steps as a graph"
        >
          <defs>
            {LINK_KINDS.map((k) => (
              <marker
                key={k}
                id={`arrow-${k}`}
                viewBox="0 0 8 8"
                refX="7"
                refY="4"
                markerWidth="5"
                markerHeight="5"
                orient="auto-start-reverse"
              >
                <path d="M0 0 8 4 0 8z" className={styles[`mark_${k}`]} />
              </marker>
            ))}
          </defs>
          <g
            className={dragging ? undefined : styles.moving}
            transform={`translate(${view.x} ${view.y}) scale(${view.scale})`}
          >
            {layout.bands.map((band) => (
              <g key={band.cycle}>
                <rect
                  className={styles.band}
                  x="4"
                  y={band.y - 4}
                  width={layout.width - 8}
                  height={band.height + 4}
                  rx="10"
                />
                <text className={styles.cycle} x="16" y={band.y + 14}>
                  {`Cycle ${band.cycle + 1}`}
                </text>
                {band.columns.map((c) => (
                  <text key={c.phase} className={styles.phase} x={c.x} y={band.y + 32}>
                    {phaseWord(c.phase).toUpperCase()}
                  </text>
                ))}
              </g>
            ))}
            {/* Lit threads are drawn last so they lie on top of the faded ones. */}
            {[...layout.links.filter((l) => !lit || !touches(l)), ...litLinks].map((link) => (
              <path
                key={`${link.from}>${link.to}>${link.kind}`}
                d={link.d}
                className={`${styles.link} ${styles[`link_${link.kind}`]} ${
                  lit ? (touches(link) ? styles.lit : styles.faded) : ""
                }`}
                markerEnd={`url(#arrow-${link.kind})`}
              />
            ))}
            {order.map((placed, i) => (
              <Node
                key={placed.step.id}
                placed={placed}
                dim={Boolean(lit) && placed.step.id !== lit && !litNodes.has(placed.step.id)}
                onHover={(on) =>
                  setHovered((h) => (on ? placed.step.id : h === placed.step.id ? null : h))
                }
                selected={placed.step.id === selected}
                onSelect={() => {
                  if (!wasDrag()) onSelect(placed.step.id);
                }}
                onKey={onKey(i)}
                register={(el) => {
                  if (el) nodes.current.set(placed.step.id, el);
                  else nodes.current.delete(placed.step.id);
                }}
              />
            ))}
          </g>
        </svg>
      </div>
      {/* Under the graph, so nothing covers it: what the threads mean, then the view controls. */}
      <div className={styles.foot}>
        {kinds.length > 0 && (
          <ul className={styles.legend} aria-label="What the threads mean">
            {kinds.map((k) => (
              <li key={k}>
                <svg width="28" height="8" aria-hidden="true" focusable="false">
                  <path d="M1 4h26" className={`${styles.link} ${styles[`link_${k}`]}`} />
                </svg>
                {linkWords(k)}
              </li>
            ))}
          </ul>
        )}
        <div className={styles.tools} role="toolbar" aria-label="Graph view">
          <Button icon="zoomOut" aria-label="Zoom out" onClick={() => zoomBy(1 / 1.25)} />
          <Button icon="zoomIn" aria-label="Zoom in" onClick={() => zoomBy(1.25)} />
          <Button icon="fit" onClick={() => fit()}>
            Fit
          </Button>
        </div>
      </div>
    </div>
  );
}
