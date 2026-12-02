# Agents and enrollment

An agent runs on each host Domovoi watches. It connects out to the hub, so the host needs no open ports. The connection is TLS, and both sides prove who they are: the agent pins the hub's certificate, and the hub checks a signature made with the agent's own key.

## Enrolling a host

In the web UI, open **Hosts** and choose **Add host**. The dialog has three steps:

1. **Create an invite.** Type a name for the host, in lower-case letters, digits and dashes, and choose **Create invite**. If the host is new, this registers it.
2. **Copy the command.** The dialog shows one command, valid for 15 minutes, with a countdown to its expiry. Below it is the hub's certificate fingerprint. The command already carries it, and the agent prints the same value, so you can check that they match.

   ```text
   domovoi agent enroll --hub wss://hub.lan:7421/ --token <token> --fingerprint 3A:9F:…:C2
   ```

3. **Wait for the agent.** Run the command on the host. The agent makes a new key pair, connects, checks that the hub's certificate matches the fingerprint, and sends its public key together with the token. The dialog notices when the agent connects, says which host it is and links to its page.

If the invite runs out first, the dialog says so. Choose **New invite** for a fresh command. **Done** closes the dialog.

The token works once. The hub keeps only its SHA-256, so a copy of the database cannot enroll anything. A wrong, used or expired token is refused after a short delay.

The address in the command comes from `[agent_server] public_url`. Without it, the hub uses `wss://<hub name>:<port>`.

## The certificate

On first start the hub creates a self-signed certificate under `<data_dir>/tls/`, valid for 10 years. Its key is readable by the hub user only. Agents trust that certificate and no other: names and certificate authorities play no part.

Keep `<data_dir>/tls/` with your backups. If the certificate is lost, the hub makes a new one, and every agent must enroll again.

## Connecting

Each time it connects, the agent says hello. The hub answers with a random challenge, which the agent signs with its key. The signature also covers the TLS session itself, so it cannot be replayed on another connection. Only then does the session start and the hub send work to the agent.

The hub refuses an agent that it does not know, one that has been revoked, or one whose protocol `major.minor` differs from its own. A new connection from the same agent replaces the old one. An identity is never reused: a handshake that finishes after its agent was revoked or replaced is refused, even if its signature is genuine, so an old connection cannot take the session back.

## The host's icon

Each host is drawn with a machine icon wherever it appears: on **Hosts**, its own page, the
Knowledge page, notes, the Operator and every host menu. The hub guesses it from the host's profile.
A container agent is a container and an external host is a cloud. A NAS, firewall, router or hypervisor system (TrueNAS, Unraid,
pfSense, OpenWrt, Proxmox and the like) gets its own icon. A 64-bit or 32-bit ARM machine with
16 GiB of memory or less is a single-board computer. A machine with its own battery is a laptop (a
wireless mouse's, keyboard's or UPS's battery does not count). Everything else is a server.

To choose another, select the icon beside the host's name on its page and pick one; **Automatic**
goes back to the guess. The change is recorded in the audit log as `host.icon_set`.

## Revoking and re-enrolling

Revoking a host's agent closes its connection at once, and the agent can never connect again with that key. In the web UI, open the host's page, choose its actions menu and then **Revoke agent** (the same entry is in the menu of each row on **Hosts**). The dialog names the host and asks you to type its name before the button works.

To reinstall a host, create a new invite for it with **Add host** and enroll again. The new agent replaces the old one, and the old key is revoked.

## Host down, agent down, or the hub's own network

Agents send a heartbeat every `[agent_server] heartbeat` (10 seconds by default). When an agent has been silent for three heartbeats, the hub looks into it once:

1. **The hub doubts itself first.** It checks that its own gateway answers and that it can reach `[agent_server] self_check` (`1.1.1.1:53` by default). If not, it reports `hub.network_degraded` about itself and blames no host. The incident resolves when the network answers again, also after a hub restart.
2. **Then it probes the host.** It uses the host's `[[probes]]` TCP targets if there are any, otherwise the address the agent last connected from, on ports 22 and 443. A refused connection still means the host is up.
   - The host answers: `agent.down`, a warning. The machine is up, but its agent is not.
   - Nothing answers: `host.down`, critical, sent at once.

These become incidents like any other. When the agent is heard from again, they resolve.

```toml
[agent_server]
bind = "0.0.0.0:7421"
public_url = "wss://hub.lan:7421"
self_check = "1.1.1.1:53"
heartbeat = "10s"

[[probes]]
host = "nas"
kind = "tcp"
target = "nas.lan:445"
```
