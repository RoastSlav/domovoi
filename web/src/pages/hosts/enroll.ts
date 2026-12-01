/**
 * The commands that enroll a new agent, built from the hub's invite. The token goes into the
 * installer through an environment variable, never a flag, so it stays out of process lists.
 */
import type { Schemas } from "../../api/client";

/** Where the new agent will run. */
export type Place = "fresh" | "installed" | "container";

const INSTALLER = "https://github.com/RoastSlav/domovoi/releases/latest/download/install.sh";
const COMPOSE = "https://raw.githubusercontent.com/RoastSlav/domovoi/main/deploy/compose/agent.yml";

/** The value of one `--flag value` in the hub's enroll command. */
function flag(command: string, name: string): string {
  return command.match(new RegExp(`--${name} (\\S+)`))?.[1] ?? "";
}

/** One command to run, with a short line on what it does. */
export type Step = { what: string; command: string };

/** The commands for `place`, in the order to run them. */
export function enrollSteps(invite: Schemas["InviteDto"], name: string, place: Place): Step[] {
  const hub = flag(invite.command, "hub");
  const enroll = invite.command.replace(/^domovoi /, "");
  switch (place) {
    case "fresh":
      return [
        {
          what: "Installs Domovoi as an agent, enrolls it and starts it.",
          command:
            `curl -fsSL ${INSTALLER} | sudo DOMOVOI_ENROLL_TOKEN=${invite.token} ` +
            `sh -s -- --role agent --hub ${hub} --fingerprint ${invite.fingerprint} --name ${name}`,
        },
      ];
    case "installed":
      return [
        { what: "Enrolls the agent that is already installed.", command: `sudo ${invite.command}` },
        { what: "Starts it.", command: "sudo systemctl enable --now domovoi-agent" },
      ];
    case "container":
      return [
        { what: "Downloads the Compose file for the agent.", command: `curl -fsSLO ${COMPOSE}` },
        {
          what: "Enrolls the agent inside its container.",
          command: `docker compose -f agent.yml run --rm agent ${enroll}`,
        },
        { what: "Starts it.", command: "docker compose -f agent.yml up -d" },
      ];
  }
}
