/**
 * Settings: how the hub is (a strip above everything), then the groups in a list on the left and
 * the open group's sections on the right. Changes collect per group in a save bar at the foot;
 * saving reviews them, asks the password only when a change needs it, and follows the hub's
 * restart to the real result. Unsaved changes in other groups stay and are marked in the list.
 * On a phone the list and a group are two views.
 */
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Link, useLocation, useParams } from "react-router";
import { Icon } from "../../ui/icons";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { useApply } from "./apply";
import { SettingsContext, baseline, savedAt, type SettingsState } from "./context";
import { GroupNav, type GroupMarks } from "./GroupNav";
import { GROUPS } from "./groups";
import { HealthStrip } from "./HealthStrip";
import { withDraft, type Draft, type Drafts } from "./model";
import { useSchema, useSettings } from "./queries";
import { useCardFromHash } from "./useCardFromHash";
import { groupOf, reviewRows } from "./review";
import { SaveBar } from "./SaveBar";
import type { GroupSpec } from "./spec";
import { Section } from "./Section";
import styles from "./Settings.module.css";

const byGroup = (drafts: Drafts, group: string): Drafts =>
  Object.fromEntries(Object.entries(drafts).filter(([p]) => (groupOf(p)?.id ?? "") === group));

/** The Settings page. */
export function SettingsPage() {
  const { group: param } = useParams();
  const { hash } = useLocation();
  // `/settings#triage.per_run.seconds` opens the group that holds that setting.
  const named = param ? undefined : groupOf(decodeURIComponent(hash.slice(1)));
  const group = (GROUPS.find((g) => g.id === param) ?? named ?? GROUPS[0]) as GroupSpec;
  const settings = useSettings();
  const schema = useSchema();
  const [drafts, setDrafts] = useState<Drafts>({});
  const [problems, setProblems] = useState<Record<string, string>>({});
  const editable = settings.data?.editable;

  const drop = useCallback(
    (sent: Drafts) =>
      setDrafts((d) => Object.fromEntries(Object.entries(d).filter(([p]) => !(p in sent)))),
    [],
  );
  const restore = useCallback((sent: Drafts) => setDrafts((d) => ({ ...sent, ...d })), []);
  const apply = useApply({ editable, onSent: drop, onRestore: restore, onProblems: setProblems });

  // A group opened while scrolled down starts at its top, not halfway down another group's
  // height. Runs before paint, so the old scroll position is never drawn with the new group.
  const layout = useRef<HTMLDivElement>(null);
  const shownGroup = useRef(group.id);
  useLayoutEffect(() => {
    if (shownGroup.current === group.id) return;
    shownGroup.current = group.id;
    const top = layout.current?.getBoundingClientRect().top;
    if (top !== undefined && top < 0) window.scrollBy({ top: top - 16, behavior: "instant" });
  }, [group.id]);

  useCardFromHash(Boolean(settings.data));

  // Leaving the page with unsaved changes asks the browser to confirm.
  const dirty = Object.keys(drafts).length > 0;
  useEffect(() => {
    if (!dirty) return;
    const warn = (e: BeforeUnloadEvent) => e.preventDefault();
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [dirty]);

  const state: SettingsState | null = useMemo(() => {
    if (!settings.data || !editable) return null;
    const summary = settings.data;
    return {
      summary,
      editable,
      schema: schema.data ?? {},
      drafts,
      problems: {
        ...Object.fromEntries(editable.issues.map((i) => [i.path, i.message])),
        ...problems,
      },
      set: (path: string, next: Draft) =>
        setDrafts((d) =>
          withDraft(d, path, next, baseline({ summary, editable }, schema.data, path, next)),
        ),
      undo: (path: string) =>
        setDrafts((d) => {
          const rest = { ...d };
          delete rest[path];
          return rest;
        }),
    };
  }, [settings.data, editable, schema.data, drafts, problems]);

  const marks = useMemo(() => {
    const out = new Map<string, GroupMarks>();
    for (const g of GROUPS)
      out.set(g.id, { unsaved: Object.keys(byGroup(drafts, g.id)).length, problems: false });
    for (const p of Object.keys(state?.problems ?? {})) {
      const g = groupOf(p);
      if (g) out.set(g.id, { ...(out.get(g.id) ?? { unsaved: 0 }), problems: true });
    }
    return out;
  }, [drafts, state?.problems]);

  const mine = byGroup(drafts, group.id);
  const rows = state ? reviewRows(mine, (p) => savedAt(state, p), state.schema) : [];

  return (
    <section
      className={styles.page}
      aria-labelledby="settings-title"
      data-view={param || named ? "group" : "list"}
    >
      <h1 id="settings-title" className="visually-hidden">
        Settings
      </h1>
      <HealthStrip last={editable?.last_apply} phase={apply.phase} />
      {settings.isError && !settings.data ? (
        <LoadError error={settings.error} onRetry={() => void settings.refetch()} />
      ) : !settings.data || schema.isPending ? (
        <Loading label="Reading the settings" delay={300} />
      ) : !state ? (
        <EmptyPanel title="Settings come from hub.toml">
          This hub runs from a fixed configuration, so nothing can be changed here. Edit hub.toml
          and restart the hub.
        </EmptyPanel>
      ) : (
        <SettingsContext.Provider value={state}>
          <div ref={layout} className={styles.layout}>
            <GroupNav groups={GROUPS} selected={group.id} marks={marks} />
            <div className={styles.pane}>
              <Link to="/settings" className={styles.back}>
                <Icon name="back" /> All settings
              </Link>
              <div key={group.id} className={styles.sections}>
                {group.sections.map((s) => (
                  <Section key={s.id} section={s} />
                ))}
              </div>
              <SaveBar
                rows={rows}
                group={group.title}
                phase={apply.phase}
                onSubmit={(password) => apply.submit(mine, password)}
                onDiscard={() => drop(mine)}
                onDone={apply.reset}
                onReload={() => {
                  apply.reset();
                  void settings.refetch();
                }}
              />
            </div>
          </div>
        </SettingsContext.Provider>
      )}
    </section>
  );
}
