/**
 * Policy: what Domovoi may do on its own. Whether it acts alone right now sits above every tab,
 * so it is never hidden. Four tabs: Rules (the active version), Draft (where rules change),
 * History (published versions) and Shadow (recorded decisions and replays). The tab sits in
 * the address, so a view can be linked.
 */
import { Link, useNavigate, useSearchParams } from "react-router";
import { Button } from "../../ui/kit";
import { LoadError, Loading } from "../../ui/states";
import { useSlidingIndicator } from "../../ui/useSlidingIndicator";
import { Result } from "../incidents/Result";
import { AutonomyStrip } from "./AutonomyStrip";
import { useSaveRules } from "./draftSave";
import { DraftTab } from "./DraftTab";
import { HistoryTab } from "./HistoryTab";
import { usePolicyNames } from "./names";
import { usePolicy, useVersion } from "./queries";
import { actsAlone } from "./RuleLine";
import { RulesTab } from "./RulesTab";
import { ShadowTab } from "./ShadowTab";
import list from "../../ui/listPage.module.css";
import styles from "./Policy.module.css";

const TABS = [
  { id: "rules", label: "Rules" },
  { id: "draft", label: "Draft" },
  { id: "history", label: "History" },
  { id: "shadow", label: "Shadow" },
] as const;

type TabId = (typeof TABS)[number]["id"];

/** Where a tab lives. */
export function policyTab(id: TabId): string {
  return id === "rules" ? "/policy" : `/policy?tab=${id}`;
}

/** The Policy page. */
export function PolicyPage() {
  const [params] = useSearchParams();
  const tab = TABS.find((t) => t.id === params.get("tab")) ?? TABS[0];
  const policy = usePolicy();
  const { names, actions, hosts } = usePolicyNames();
  const active = useVersion(policy.data?.active?.number ?? null);
  const save = useSaveRules();
  const navigate = useNavigate();
  const track = useSlidingIndicator<HTMLElement>('[aria-current="page"]', tab.id);
  const alone = (active.data?.rules ?? []).filter(actsAlone).map((r) => r.id);
  const hasDraft = Boolean(policy.data?.draft);

  const changeRules = () => {
    if (hasDraft || !policy.data) return void navigate(policyTab("draft"));
    save.mutate(
      { rules: active.data?.rules ?? [], base: null },
      { onSuccess: () => void navigate(policyTab("draft")) },
    );
  };

  return (
    <section className={`${list.page} ${styles.page}`} aria-labelledby="policy-title">
      <h1 id="policy-title" className="visually-hidden">
        Policy
      </h1>
      <AutonomyStrip alone={alone} />
      <header className={list.head}>
        <nav ref={track} aria-label="Policy sections" className={list.tabs}>
          {TABS.map((t) => (
            <Link
              key={t.id}
              to={policyTab(t.id)}
              replace
              className={list.tab}
              aria-current={t.id === tab.id ? "page" : undefined}
            >
              {t.label}
              {t.id === "draft" && hasDraft && (
                <span className={styles.dot} aria-label="(a draft is open)" role="img" />
              )}
            </Link>
          ))}
        </nav>
        {tab.id === "rules" && (
          <div className={styles.headActions}>
            <Button
              variant="primary"
              icon="note"
              disabledReason={save.isPending ? "Starting a draft…" : undefined}
              onClick={changeRules}
            >
              {hasDraft ? "Open the draft" : "Change rules"}
            </Button>
          </div>
        )}
      </header>
      {save.isError && <Result of={save} success="" />}

      {policy.isError ? (
        <LoadError error={policy.error} onRetry={() => void policy.refetch()} />
      ) : !policy.data || !hosts.data ? (
        <Loading label="Loading the policy" delay={300} />
      ) : (
        <div key={tab.id} className={styles.swap}>
          {tab.id === "rules" && (
            <RulesTab overview={policy.data} names={names} hosts={hosts.data} />
          )}
          {tab.id === "draft" && (
            <DraftTab overview={policy.data} names={names} hosts={hosts.data} actions={actions} />
          )}
          {tab.id === "history" && (
            <HistoryTab overview={policy.data} names={names} hosts={hosts.data} />
          )}
          {tab.id === "shadow" && (
            <ShadowTab overview={policy.data} names={names} hosts={hosts.data} />
          )}
        </div>
      )}
    </section>
  );
}
