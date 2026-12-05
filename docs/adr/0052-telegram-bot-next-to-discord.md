# 0052. A Telegram bot next to Discord

- Status: Accepted
- Date: 2026-12-05

## Context

The Discord bot ([0010](0010-discord-first.md)) is the only two-way chat. Some owners use Telegram instead: they want the same incident cards with buttons, the card updated in place, a thread per incident, the same commands, and the same rule that only people they name can press anything. `ChatGateway` is a port ([0010](0010-discord-first.md)), the hub already runs a list of gateways, and every interaction goes to one authorizer ([0007](0007-human-only-approvals.md)), so a second adapter needs no new authorization.

Telegram differs from Discord in ways that shape the adapter:

- The bot token is part of every request URL (`/bot<token>/<method>`), so any URL that reaches an error, a log line or a span leaks it.
- A button's callback data is limited to 64 bytes. Discord's custom id (100 bytes) holds an approval's token and plan hash prefix; Telegram's cannot.
- There is no gateway connection to keep. A bot receives updates by long polling or by a webhook, which needs an inbound public address.
- Threads are a forum topic when the group is a forum, and replies to the card otherwise.

## Decision

1. **A new `ChatGateway` in `domovoi-chat`, `src/telegram/`, next to `discord/`.** `TelegramGateway` posts and edits cards, opens threads and replies, and also implements `Notifier` for digests, like the Discord bot. The gateway only translates: every press, command and thread message goes to the hub's `InteractionSink`, which alone authorizes. No authorization logic, no new command and no new approval path is added. The command set is Discord's (`status`, `incidents`, `mute`, `digest`), registered with `setMyCommands` for the incident chat, and the hub's chat tests that say chat cannot approve a destructive step, or approve by typing, now also run for Telegram.

2. **Config `[telegram]`, shaped like `[discord]`.** `enabled` (default `false`), `bot_token` (secret), `chat_id` (a string holding the numeric id, negative for a group; a TOML integer is accepted too) and `allowed_user_ids` (numeric Telegram user ids, required when enabled). Validation, the schema snapshot, the `hub.toml` examples, the settings API (the token is shown only as `[set]` or `[unset]`) and the connection test (`POST /api/v1/settings/test/telegram`) follow Discord's. Changing `telegram.allowed_user_ids` needs the password again, as Discord's does. Each platform has its own allowlist: a Discord id never opens Telegram.

3. **Updates by long polling.** `getUpdates` with a 50 second timeout; no webhook and no inbound port. The offset is kept in memory. Discord keeps no state to persist, so on start the gateway skips what piled up while the hub was down (`offset=-1`): a button pressed or a command typed minutes ago does not run after a restart. A failed poll is retried from the same offset with a growing pause, reported to the hub as gateway trouble. A refused token ends the gateway and raises the same finding Discord does.

4. **Cards.** `sendMessage` with `parse_mode=HTML`; every piece of text is escaped. The card's buttons become an inline keyboard in rows of two, and the card is edited in place with `editMessageText`. The title links to the incident's page, which is also how a reply to a card is traced back to its incident after a restart. Replies from the hub, which are written in Markdown, are converted from bold, code and fences; anything else is escaped, and text Telegram will not parse is sent as plain text. A press is always answered with `answerCallbackQuery`, carrying the sink's reply.

5. **Callback data.** Ack, Mute, Unmute and Details carry a verb and the incident id (24 bytes). An approval or denial carries a short id, the first 6 bytes of a hash of the button, which the gateway maps back to the button and its token. The map holds the newest 1,024 approvals. After a hub restart, an approval button on an old card answers "This button has expired" until the card is drawn again; nothing runs from a button the gateway does not know. The token is never in callback data.

6. **Threads.** If `getChat` says the chat is a forum, an incident gets a topic (`createForumTopic`); if the bot may not manage topics, or the chat is not a forum, replies to the card are the thread (`reply_parameters`). `open_thread` returns the existing thread for a card. A message in an incident's topic, or a reply to its card, is a follow-up question; the incident comes from the topic, from messages the bot sent, or from the card's title link. A message that is neither is ignored. Telegram delivers a group message to a bot only if the bot's privacy mode is off or the message is a command or a reply to the bot, so a topic thread needs privacy mode off (`/setprivacy` in BotFather).

7. **Destructive steps stay in the web UI.** The card shows the same **Approve in web UI** link; a link button never reaches the hub. If Telegram refuses a link (an address it cannot open), the card is sent again without link buttons.

8. **The token is a secret everywhere.**
   - `BotApi` is the only place a URL is built. It holds the token in a `SecretString`, has a `Debug` that shows no token, does not follow redirects, and removes the URL from every transport error and the token from every error text.
   - Rate limits (429) become `ChatError::RateLimited` with Telegram's `retry_after`.
   - Tests assert that no error, `Debug` output or captured log line at any level, including the HTTP stack's, contains the token, whatever Telegram answers; that the settings API and the audit log never carry it; and that a Telegram-shaped token or `bot<token>` URL is redacted by the engine's pattern redactor when it shows up elsewhere.

9. **Both gateways run side by side.** The hub builds a gateway per enabled platform and one interaction authorizer per gateway, each with its own allowlist. Digests go to every notifier, so with both enabled each digest lands in both chats.

10. **Settings UI.** A "Telegram bot" card in Settings → Notifications after the Discord cards, built from the same section spec as the Discord bot card: toggle, needs, fields, and **Send a test message**.

## Consequences

- An owner can run the incident workflow from Telegram with the same limits as from Discord: only listed users act, everything goes through the one authorizer, destructive steps stay in the web UI.
- Approval buttons on a card drawn before a hub restart stop working until the card is next updated. Ack, Mute, Details and replies keep working. This is the price of not storing callback tokens outside memory; the web UI always works.
- A free-text reply in a forum topic is not traced back to its incident after a restart (Telegram sends only the topic's first message with it), so questions in a topic need the topic to have been opened or used since the hub started; replies to the card always work.
- The Telegram settings test calls the real Bot API, as the Discord test calls Discord.

## Alternatives considered

- **A webhook for updates:** needs a public inbound address and a secret path, and the hub would need a new route. Polling needs only outbound HTTPS, as the Discord gateway does.
- **Storing callback tokens in the database:** survives restarts, but puts approval tokens in a table for a platform feature; the web UI is the fallback for an expired button.
- **Longer callback data by splitting the token:** Telegram's limit is 64 bytes and a token alone is 32.
- **Authorizing by chat membership:** anyone in the group could press. The allowlist of user ids is the rule, as for Discord.
- **A shared allowlist for all platforms:** a Discord id and a Telegram id can be the same number.
