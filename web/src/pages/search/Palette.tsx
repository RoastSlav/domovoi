/**
 * The quick search over the current page (Ctrl K, or Search in the top bar). It opens at once
 * and gets out of the way faster: a palette used fifty times a day carries no flourish. Arrows
 * move one highlight that slides between rows, Tab jumps a group, Enter opens, Ctrl+Enter shows
 * every result on the search page, Escape or a click outside closes.
 */
import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useNavigate } from "react-router";
import { useTransitionNavigate } from "../../shell/transition";
import { Icon } from "../../ui/icons";
import { Kbd, RowButton } from "../../ui/kit";
import { describeError } from "../../ui/states";
import { useSlidingIndicator } from "../../ui/useSlidingIndicator";
import { useAskOperator } from "../operator/ask";
import { HitBody, Sewing } from "./HitRow";
import type { Hit } from "./hits";
import { rememberOpened, useSearch, useSettled } from "./queries";
import { groupStep, resultCount, resultRows, startRows } from "./rows";
import { useGlideHeight } from "./useGlideHeight";
import styles from "./Search.module.css";

/** The palette. It stays mounted so it can fade out; `open` drives the native dialog. */
export function Palette({ open, onClose }: { open: boolean; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const id = useId();
  const [text, setText] = useState("");
  const [active, setActive] = useState(0);
  const settled = useSettled(text, 90);
  const search = useSearch({ text: settled, limit: 4 });
  const navigate = useNavigate();
  const go = useTransitionNavigate();
  const ask = useAskOperator();

  // Starting rows are read when the palette opens, so a pick made a moment ago is offered.
  const rows = useMemo(
    () => (settled.trim() ? resultRows(search.groups, settled) : startRows()),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `open` refreshes the recent list
    [settled, search.groups, open],
  );
  const count = resultCount(search.groups);
  const current = rows[Math.min(active, rows.length - 1)];
  const list = useSlidingIndicator<HTMLDivElement>('[aria-selected="true"]', current?.hit.key);
  const inner = useGlideHeight<HTMLDivElement>(rows);

  // A new text starts the highlight on its best result.
  const [shownFor, setShownFor] = useState(settled);
  if (shownFor !== settled) {
    setShownFor(settled);
    setActive(0);
  }

  useEffect(() => {
    const box = dialog.current;
    if (!box) return;
    if (open && !box.open) {
      if (typeof box.showModal === "function") box.showModal();
      else box.setAttribute("open", "");
      input.current?.select();
    } else if (!open && box.open) {
      if (typeof box.close === "function") box.close();
      else box.removeAttribute("open");
    }
  }, [open]);

  // Keeps the chosen row in view as the arrows walk past the edge of the list.
  useLayoutEffect(() => {
    const row = scroller.current?.querySelector<HTMLElement>('[aria-selected="true"]');
    row?.scrollIntoView?.({ block: "nearest" });
  }, [active]);

  const choose = (hit: Hit | undefined) => {
    if (!hit) return;
    if (hit.ask !== undefined) {
      if (!ask.isPending) ask.mutate(hit.ask, { onSuccess: onClose });
      return;
    }
    if (!hit.to) return;
    rememberOpened(hit);
    onClose();
    go(hit.to);
  };

  const seeAll = () => {
    const q = text.trim();
    if (!q) return;
    onClose();
    navigate(`/search?q=${encodeURIComponent(q)}`);
  };

  const onKey = (event: React.KeyboardEvent) => {
    const last = rows.length - 1;
    if (event.key === "ArrowDown") setActive((i) => (i >= last ? 0 : i + 1));
    else if (event.key === "ArrowUp") setActive((i) => (i <= 0 ? last : i - 1));
    else if (event.key === "Tab") setActive((i) => groupStep(rows, i, event.shiftKey ? -1 : 1));
    else if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) seeAll();
    else if (event.key === "Enter") choose(current?.hit);
    else return;
    event.preventDefault();
  };

  const failed = search.error && !search.groups.length;
  return (
    <dialog
      ref={dialog}
      className={styles.palette}
      aria-label="Search"
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onMouseDown={(event) => {
        // The dialog itself is only hit outside its box: a click on the dimmed page closes it.
        if (event.target === dialog.current) onClose();
      }}
    >
      <div className={styles.field}>
        <Icon name="search" size={18} />
        <input
          ref={input}
          role="combobox"
          aria-expanded="true"
          aria-controls={`${id}-list`}
          aria-activedescendant={current ? `${id}-${active}` : undefined}
          aria-autocomplete="list"
          className={styles.input}
          value={text}
          placeholder="Search hosts, incidents, notes, settings…"
          onChange={(event) => setText(event.target.value)}
          onKeyDown={onKey}
          spellCheck={false}
          autoComplete="off"
        />
        <Sewing shown={search.stale || ask.isPending} />
        <Kbd>Esc</Kbd>
      </div>
      <div ref={scroller} className={styles.scroller}>
        <div ref={inner} className={styles.glide}>
          <div className={styles.glideInner}>
            {settled.trim() && !search.waiting && !failed && count === 0 && (
              <p className={styles.none}>Nothing here matches “{settled.trim()}”.</p>
            )}
            <div
              ref={list}
              id={`${id}-list`}
              role="listbox"
              aria-label="Results"
              className={styles.list}
              data-stale={search.stale || undefined}
            >
              {rows.map((row, i) => (
                <div key={row.hit.key} className={styles.slot} role="presentation">
                  {row.heading && (
                    <p className={styles.groupHead} role="presentation">
                      {row.heading}
                      {row.count !== undefined && <span className={styles.count}>{row.count}</span>}
                    </p>
                  )}
                  <RowButton
                    id={`${id}-${i}`}
                    role="option"
                    tabIndex={-1}
                    aria-selected={i === active}
                    className={styles.row}
                    data-ask={row.hit.ask !== undefined || undefined}
                    onMouseMove={() => i !== active && setActive(i)}
                    onClick={() => choose(row.hit)}
                  >
                    <HitBody hit={row.hit} selected={i === active} />
                  </RowButton>
                </div>
              ))}
            </div>
            {failed && <p className={styles.none}>{describeError(search.error)}</p>}
            {ask.isError && <p className={styles.none}>{describeError(ask.error)}</p>}
          </div>
        </div>
      </div>
      <footer className={styles.foot}>
        <span>
          <Kbd>↑</Kbd>
          <Kbd>↓</Kbd> move
        </span>
        <span>
          <Kbd>Tab</Kbd> next group
        </span>
        <span>
          <Kbd>Enter</Kbd> open
        </span>
        {count > 0 && (
          <RowButton className={styles.seeAll} onClick={seeAll}>
            See all {count} {count === 1 ? "result" : "results"}
            <Kbd>Ctrl Enter</Kbd>
          </RowButton>
        )}
      </footer>
    </dialog>
  );
}
