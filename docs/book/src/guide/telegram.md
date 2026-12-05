# Telegram

Domovoi posts each incident as a message in one Telegram chat, with buttons under it. From the card you can acknowledge, mute, read the details and approve or deny proposed steps. The card is edited in place as the incident changes. Each incident also gets a thread, where you can ask the triage agent follow-up questions. It works like the [Discord bot](discord.md), and you can run both.

Only the Telegram users you list can do anything. Everyone else who presses a button gets "Not allowed", and their messages in threads are ignored.

Domovoi asks Telegram for news (long polling), so it needs no open port and no public address for Telegram.

## Create the bot

1. In Telegram, open [@BotFather](https://t.me/BotFather) and send `/newbot`. Pick a name and a username. BotFather answers with the token. This is `TELEGRAM_BOT_TOKEN`.
2. Optional: send `/setjoingroups` and turn it off after you have added the bot, so nobody else can add it to a group.
3. To use topics as threads (below), send `/setprivacy`, choose the bot and select **Disable**. With privacy on, Telegram does not show the bot a plain message in a topic, only commands and replies to the bot.

## Add it to a chat

Create a group, or use one you have, and add the bot as a member. For one topic per incident, turn on **Topics** in the group's settings and make the bot an administrator with the **Manage topics** right. Without topics, or without that right, each incident's thread is the replies to its card.

## Find the IDs

- **Chat ID:** add [@getidsbot](https://t.me/getidsbot) to the group and read the id it posts, then remove it. A group's id is negative, for example `-1001234567890`. Enter it with the minus sign.
- **User IDs:** each person who may act sends a message to [@userinfobot](https://t.me/userinfobot), which answers with a number. Enter these numeric IDs in **Who may press buttons**, separated by commas. Usernames (`@name`) do not work.

## Configure

In the web UI, open **Settings**, **Notifications**, **Telegram bot** and fill in the token, chat ID and **Who may press buttons**; **Send a test message** checks them. The same settings in `hub.toml`:

```toml
[telegram]
enabled = true
bot_token = { env = "TELEGRAM_BOT_TOKEN" }
chat_id = "-1001234567890"
# Who may press buttons, ask in threads and run commands.
allowed_user_ids = [123456789]
```

`enabled` is off unless you set it. Changing who may press buttons asks for your password, as for Discord.

One hub uses one bot. Do not put the same bot token in two hubs: Telegram lets only one of them poll, and the other reports trouble.

Set `[web] public_url` too. Card titles link to the incident's page in the web UI, and a reply to a card is traced back to its incident through that link.

The bot posts the daily digest and the `/digest` command's digest in the chat. If both Discord and Telegram are on, each gets the digest.

## What the buttons do

| Button | Effect |
| --- | --- |
| **Ack** | Acknowledges the incident, so reminders stop |
| **Mute 1h** | Mutes it for an hour |
| **Details** | Posts the triage report in the thread |
| **Approve** / **Deny** | Approves or denies a proposed read or write step. Each button names the skill and host and works once, expires with the step, and is tied to the plan it was drawn for. |
| **Approve in web UI** | Opens the incident in the web UI. Destructive steps can only be approved there, by typing the skill's name. |

A card whose approval buttons were drawn before the hub last restarted answers "This button has expired" until the card is updated. Use the web UI, or wait for the incident's next update.

Every press and command is recorded in the audit log with your Telegram user ID. Chat actions run as the hub's admin account, so the web UI must be set up first.

Messages in an incident's thread are follow-up questions to the triage agent, which answers there. It can only read: no message, whatever it says, approves anything. Approvals happen only through the buttons.

## Threads

In a group with topics, each incident gets a topic named after it. Write in the topic to ask a question. Otherwise the thread is the card's replies: reply to the card, or to one of the bot's replies, to ask.

## Commands

| Command | What it does |
| --- | --- |
| `/status` | Each host's agent and its open incidents |
| `/incidents` | Open incidents with their short IDs and links |
| `/mute <incident> <1h\|4h\|24h>` | Mutes an incident by the short ID on its card |
| `/digest` | Sends today's digest now |

Commands work in the incident chat, and the bot answers as a reply. They are listed in the bot's command menu.

## The bot token

The token is in the address of every request to Telegram, so Domovoi keeps it out of logs, error messages, the audit log and the API. Treat it like a password: store it as `{ env = ... }` or `{ file = ... }`, and revoke it with `/revoke` in BotFather if it leaks.
