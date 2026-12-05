# Quick start

This puts the hub and an agent on one Linux machine (x86_64 or arm64) and gets you to a first triaged card in about ten minutes. Later you can add agents on other machines, or move the hub elsewhere so it notices when a whole host goes down.

You need root on the machine, a Discord server where you can add a bot, and an API key for a model (Anthropic, OpenAI or any OpenAI-compatible server), or a Claude Code or Codex login.

## 1. Install the hub and an agent

```sh
curl -fsSL https://github.com/RoastSlav/domovoi/releases/latest/download/install.sh -o install.sh
sudo sh install.sh --role both
```

`--role both` checks the machine, verifies the download's SHA-256, installs `/usr/local/bin/domovoi` and the systemd units, starts the hub and waits until it is ready, then enrolls and starts an agent for this machine and waits until it is connected. Add `--dry-run` first to see what it would change. The installer writes no config file for the hub; on the agent it writes only `/etc/domovoi/helper.toml`. The log is `/var/log/domovoi-install.log`. See [Binary and systemd](install/binary.md) for the options and for what it creates, and [Unattended install](install/unattended.md) to run it from a script.

## 2. Create your account

The installer ends with an address to open and a single-use setup link. Open the link and create the admin account with a password of at least 12 characters. From another machine, tunnel the port (`ssh -L 7420:127.0.0.1:7420 <host>`) or install with `--bind lan` so the link uses this machine's address.

To skip the link, put the password in a file (mode 0600) and add `--admin-password-file FILE` to the install command; the account is `admin`.

## 3. Configure the hub in Settings

The web UI has no guided first run. Home says "Add your first host" until a host exists, and the rest is done under **Settings**. Each group has its own save bar, and a test button on a section checks a connection before you rely on it.

1. **Hub:** under **Hub**, **This hub** sets the name and time zone, and **Web address** sets the public URL people open. **Agents** sets **Address agents dial**. Until you set it, the enroll command uses `wss://<hub name>:7421`; you can set it at install time with `--agent-url`.
2. **Discord:** under **Notifications**, **Discord bot**: create the bot, invite it and paste its token, the channel id and the user ids that may press buttons. **Send a test message** checks it. The [Discord guide](guide/discord.md) has the clicks.
3. **Model:** under **Models**, **Model**: pick a provider and paste its key. **Ask the model** sends one short request. See [LLM providers](guide/llm-providers.md).
4. **Digest and quiet hours:** under **Notifications**, **Daily digest** sets the time of the daily summary, and **Quiet hours and reminders** sets the hours when only critical alerts get through.
5. **First host:** choose **Add host** on **Hosts**, or continue with the next section.

If a page says it cannot be loaded, the hub is unreachable: check that it is running and choose **Retry**.

## 4. Check the agent

`--role both` already enrolled the agent. On **Hosts** the machine shows as connected, and its built-in checks start: disks, memory, temperatures, containers, failed units, SMART, logins and more. See [Built-in checks](reference/checks.md).

To watch another machine, choose **Add host** on **Hosts** and follow [Install an agent](install/binary.md#install-an-agent).

## 5. Starter skills

By default nothing runs on a host without a person approving it. Two capabilities, restarting a service and blocking a network source, can be switched to run unattended; that needs an opt-in on both the hub and the host. Package installs run only when a person confirms them with their password. Helper operations that change a host need approval too, apart from those two; its read operations (disks, SMART, the kernel log and so on) need none. The agent installer copies the starter skills (eleven on a root agent, eight on the three-identities layout) into `/etc/domovoi/skills`, and on every later upgrade it adds any starter skill that is missing. Skills you edit are never overwritten. To check them:

```sh
sudo domovoi check skills /etc/domovoi/skills
```

[Writing skills](guide/skills.md) explains each one and how to add your own.

## 6. See a card

Send a synthetic critical through the whole pipeline with your real model and Discord:

```sh
sudo -u domovoi domovoi selftest
```

A card appears in your channel with a verdict, a short explanation and a thread, then resolves. For a real incident, stop a container you do not need (`docker stop <name>`) and wait two minutes: the card names the container, the triage agent explains what it found, and **Approve** on a `restart_container` proposal starts it again.

## Next

- [How it works](concepts/how-it-works.md)
- [Agents and enrollment](guide/agents.md), to watch more machines
- [Hardening](guide/hardening.md), before you expose the web UI
