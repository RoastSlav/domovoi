import { useState } from "react";
import type { Invite } from "../../api/types";
import { Countdown, CopyBlock, Field, TextInput, useRemaining } from "../../components";
import { addressFromBrowser, hubUrlOf, withHubUrl } from "./hubAddress";

/**
 * Step two: the command to run on the host. When the hub warns that the command dials its
 * own container name, the address starts as the host the browser used (same host, agent
 * port) and can be edited, so the command is right without recreating the hub.
 */
export function EnrollCommand({
  invite,
  browserHost = window.location.hostname,
}: {
  invite: Invite;
  /** The host name the browser reached the hub by. */
  browserHost?: string;
}) {
  const remaining = useRemaining(invite.expires_at);
  const given = hubUrlOf(invite.command);
  const guess = invite.warning && given ? addressFromBrowser(given, browserHost) : undefined;
  const [edited, setEdited] = useState<string>();
  const adjustable = Boolean(invite.warning && given);
  const hub = edited ?? guess ?? given;
  const command =
    hub !== undefined && adjustable ? withHubUrl(invite.command, hub) : invite.command;
  return (
    <>
      <p>
        Run this on the host. The token works once.{" "}
        {remaining > 0 ? (
          <>
            The invite expires in <Countdown remaining={remaining} until={invite.expires_at} />.
          </>
        ) : (
          "The invite has expired."
        )}
      </p>
      {invite.warning ? <p role="alert">{invite.warning}</p> : null}
      {adjustable && hub !== undefined ? (
        <Field
          label="Hub address the agent dials"
          hint={
            guess
              ? "Filled in from the address you opened this page with, on the agent port. Change it if the host reaches the hub by another name. Set [agent_server] public_url to make it permanent."
              : "Change it to an address the new host can reach. Set [agent_server] public_url to make it permanent."
          }
        >
          <TextInput
            mono
            value={hub}
            onChange={(e) => setEdited(e.target.value)}
            autoComplete="off"
            spellCheck={false}
          />
        </Field>
      ) : null}
      <CopyBlock text={command} label="Enrollment command" />
      <p>The agent pins the hub by this fingerprint. Check it matches what the agent prints:</p>
      <CopyBlock text={invite.fingerprint} label="Hub fingerprint" />
    </>
  );
}
