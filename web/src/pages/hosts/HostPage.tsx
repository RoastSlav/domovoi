/** One host: its header and controls, then its tabs (overview, checks, profile, knowledge, skills, safety, log). */
import { Link, useParams, useSearchParams } from "react-router";
import { LoadError, Loading } from "../../ui/states";
import { useSlidingIndicator } from "../../ui/useSlidingIndicator";
import { ChecksTab } from "./ChecksTab";
import { HostHeader } from "./HostHeader";
import { KnowledgeTab } from "./KnowledgeTab";
import { LogTab } from "./LogTab";
import { OverviewTab } from "./OverviewTab";
import { ProfileTab } from "./ProfileTab";
import { useHost } from "./queries";
import { SafetyTab } from "./SafetyTab";
import { SkillsTab } from "./SkillsTab";
import list from "../../ui/listPage.module.css";
import styles from "./HostPage.module.css";

const TABS = [
  { id: "overview", label: "Overview" },
  { id: "checks", label: "Checks" },
  { id: "profile", label: "Profile" },
  { id: "knowledge", label: "Knowledge" },
  { id: "skills", label: "Skills" },
  { id: "safety", label: "Safety" },
  { id: "log", label: "Agent log" },
] as const;

type TabId = (typeof TABS)[number]["id"];

/** Shows a host. */
export function HostPage() {
  const { name = "" } = useParams();
  const [params] = useSearchParams();
  const tab: TabId = TABS.find((t) => t.id === params.get("tab"))?.id ?? "overview";
  const host = useHost(name);
  const track = useSlidingIndicator<HTMLElement>('[aria-current="page"]', tab);

  if (host.isPending) return <Loading label="Loading the host" />;
  if (host.isError) return <LoadError error={host.error} onRetry={() => void host.refetch()} />;
  const detail = host.data;
  const connected = detail.host.connected;

  return (
    <article className={styles.page} aria-labelledby="host-title">
      <HostHeader host={detail.host} />
      <nav ref={track} aria-label="Host sections" className={`${list.tabs} ${styles.tabs}`}>
        {TABS.map((t) => (
          <Link
            key={t.id}
            to={`?tab=${t.id}`}
            replace
            className={list.tab}
            aria-current={t.id === tab ? "page" : undefined}
          >
            {t.label}
          </Link>
        ))}
      </nav>
      <div key={tab} className={styles.swap}>
        {tab === "overview" && <OverviewTab detail={detail} />}
        {tab === "checks" && <ChecksTab name={name} />}
        {tab === "profile" && <ProfileTab name={name} connected={connected} />}
        {tab === "knowledge" && <KnowledgeTab name={name} />}
        {tab === "skills" && <SkillsTab name={name} connected={connected} />}
        {tab === "safety" && <SafetyTab name={name} connected={connected} />}
        {tab === "log" && <LogTab name={name} connected={connected} />}
      </div>
    </article>
  );
}
