/**
 * The host's profile: what the machine looks like while it behaves normally. The hub collects it
 * when the agent first connects and when asked; the Operator reads it when it investigates, to
 * tell what is new from what is usual. Each tool's output can be opened and copied; a tool that
 * did not answer says why and where to fix it.
 */
import { useState } from "react";
import { ApiError } from "../../api/client";
import { Button, Panel, SectionHeading } from "../../ui/kit";
import { EmptyPanel, LoadError, Loading } from "../../ui/states";
import { Result } from "../incidents/Result";
import { Time } from "../incidents/Time";
import { parseProfile } from "./profile";
import { ProfileSection } from "./ProfileSection";
import { useHostCommands, useProfile } from "./queries";
import styles from "./Profile.module.css";

/** The hub answers 404 until it has collected a profile. */
function isMissing(error: unknown): boolean {
  return error instanceof ApiError && error.status === 404;
}

/** The Profile tab. */
export function ProfileTab({ name, connected }: { name: string; connected: boolean }) {
  const profile = useProfile(name);
  const { collectProfile } = useHostCommands(name);
  const [open, setOpen] = useState<string | null>(null);
  const offline = connected ? undefined : "The agent is not connected, so nobody can answer.";
  const collect = (
    <Button
      icon="refresh"
      onClick={() => collectProfile.mutate()}
      disabledReason={collectProfile.isPending ? "Collecting…" : offline}
    >
      {profile.data ? "Collect again" : "Collect now"}
    </Button>
  );

  if (profile.isPending) return <Loading label="Reading the profile" />;
  if (profile.isError && !isMissing(profile.error)) {
    return <LoadError error={profile.error} onRetry={() => void profile.refetch()} />;
  }
  if (!profile.data) {
    return (
      <EmptyPanel title="No profile yet" action={collect}>
        The hub collects one when the agent first connects: what runs, what listens, how busy the
        machine is. The Operator compares against it when something goes wrong.
      </EmptyPanel>
    );
  }
  const parsed = parseProfile(profile.data);
  const failed = parsed.sections.filter((s) => !s.ok).length;
  return (
    <div className={styles.page}>
      <Panel className={styles.intro}>
        <div className={styles.introText}>
          <p className={styles.lead}>What normal looks like on {name}.</p>
          <p className={styles.soft}>
            Collected <Time at={profile.data.collected_at} />. The Operator reads it when it
            investigates, to tell what is new from what is usual. Collecting again replaces it.
          </p>
        </div>
        <div className={styles.introAction}>
          {collect}
          <Result of={collectProfile} success="Collected." />
        </div>
      </Panel>
      <section aria-labelledby="sections-title" className={styles.block}>
        <SectionHeading
          id="sections-title"
          note={`${parsed.sections.length - failed} answered${failed ? ` · ${failed} did not` : ""}`}
        >
          What each tool saw
        </SectionHeading>
        <Panel as="ul" className={styles.sections}>
          {parsed.sections.map((s) => (
            <ProfileSection
              key={s.title}
              section={s}
              open={open === s.title}
              onToggle={() => setOpen(open === s.title ? null : s.title)}
            />
          ))}
        </Panel>
        {parsed.notCollected.length > 0 && (
          <p className={styles.soft}>
            Not collected, because they need to be told what to read:{" "}
            {parsed.notCollected.join(", ")}.
          </p>
        )}
      </section>
    </div>
  );
}
