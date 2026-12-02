/** Whether the agent watches the host's containers, and who decides: the hub, the agent or agent.toml. */
import { Segmented } from "../../ui/fields";
import { StatusText } from "../../ui/kit";
import { LoadError, Loading } from "../../ui/states";
import { Result } from "../incidents/Result";
import { useDocker, useHostCommands } from "./queries";
import styles from "./Checks.module.css";

/** The container switch at the top of the Containers group. */
export function ContainersSwitch({ name }: { name: string }) {
  const docker = useDocker(name);
  const { saveDocker } = useHostCommands(name);
  if (docker.isPending) return <Loading label="Reading the container runtime" delay={300} />;
  if (docker.isError)
    return <LoadError error={docker.error} onRetry={() => void docker.refetch()} />;
  const d = docker.data;
  const value = d.choice === null || d.choice === undefined ? "agent" : d.choice ? "on" : "off";
  return (
    <div className={styles.switch}>
      <div className={styles.switchText}>
        {d.enabled ? (
          <StatusText tone="sage" icon="ok">
            {d.engine ? `${d.engine} is watched` : "Containers are watched"}
          </StatusText>
        ) : (
          <StatusText tone="soft" icon="close">
            Containers are not watched
          </StatusText>
        )}
        <small>
          {d.problem ??
            (d.available
              ? "An engine answered on this host."
              : "No container engine answered on this host.")}
        </small>
      </div>
      {d.locked ? (
        <p className={styles.locked}>
          Set in agent.toml on the host (<code>[docker] enabled</code>); change it there.
        </p>
      ) : (
        <Segmented
          label="Watch containers"
          value={value}
          onChange={(v) => saveDocker.mutate(v === "agent" ? null : v === "on")}
          options={[
            { value: "on", label: "On" },
            { value: "off", label: "Off" },
            { value: "agent", label: "Agent decides" },
          ]}
        />
      )}
      <Result
        of={saveDocker}
        success={
          d.connected
            ? "Saved and sent to the agent."
            : "Saved; the agent gets it when it connects."
        }
      />
    </div>
  );
}
