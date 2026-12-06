# LLM providers

Triage needs a language model. Domovoi talks to it through one of three adapters:

- `anthropic`: the Anthropic Messages API.
- `openai_compatible`: any server with an OpenAI-style Chat Completions endpoint, such as OpenAI, OpenRouter, Ollama, LM Studio or vLLM.
- `cli`: a coding-agent CLI already installed and logged in on the hub machine, run in print mode.

Configure one provider as `[llm.primary]` and, optionally, a fallback as `[llm.secondary]` in `hub.toml`. Keep API keys in an environment variable or a file, never inline.

In the web setup and on **Settings → Models**, choose the provider first. API providers show the model, base URL and API key fields; CLI providers show only the CLI options. **Show its models** asks the provider for its model IDs with the values on the page, saved or not, and lists them; **Use** on one fills the Model field. You can also enter a model ID manually, which is useful when a compatible server has no model-list endpoint.

## Fallback models

An API provider can list up to five of its other models in `fallback_models`. When its
main model fails, the same request is retried on those models, in order, with the same
base URL and key:

```toml
[llm.primary]
kind = "openai_compatible"
base_url = "https://api.openai.com/v1"
model = "gpt-5"
fallback_models = ["gpt-5-mini", "gpt-4.1-mini"]
```

Fallback models work only with the `anthropic` and `openai_compatible` kinds; a `cli`
provider always runs the same program. In the web UI they are the **Fallback models**
field of the Model and Fallback model cards on **Settings → Models**; Enter or a comma
adds each one.

Triage tries every model of a provider before moving to the other provider: the primary
model, its fallback models, then the secondary model and its fallback models. The first
provider that answers wins.

## Fallback provider

The Fallback model card on **Settings → Models**, or `[llm.secondary]` in `hub.toml`, sets up a second, optional provider:

```toml
[llm.secondary]
kind = "openai_compatible"
base_url = "http://localhost:11434/v1"
model = "qwen3:14b"
```

Triage, follow-up questions and the general chat try the fallback whenever the main provider fails for any reason: no connection, rate limited, refused credentials, an answer Domovoi cannot read, or an answer that is not usable. When every provider fails, the failure says why each one did.

## Anthropic

```toml
[llm.primary]
kind = "anthropic"
model = "claude-sonnet-5-5"            # any model your key can use
api_key = { env = "ANTHROPIC_API_KEY" }
# base_url = "https://api.anthropic.com"   # optional, for a proxy or gateway
```

## OpenAI and OpenAI-compatible servers

`base_url` is the API root that `/chat/completions` is appended to. It usually ends in `/v1`.

```toml
[llm.primary]
kind = "openai_compatible"
base_url = "https://api.openai.com/v1"
model = "gpt-5"
api_key = { env = "OPENAI_API_KEY" }
```

### Ollama

Local servers usually need no key; leave `api_key` out and no `Authorization` header is sent.

```toml
[llm.primary]
kind = "openai_compatible"
base_url = "http://localhost:11434/v1"
model = "qwen3:14b"
```

Choose a model that supports tool calling. Triage works with tools; without them, answers are much less specific.

### Capability fallback

Some OpenAI-compatible servers accept only a subset of the Chat Completions request. Domovoi handles that without extra configuration:

- If a server refuses the optional `stream_options` field (streamed usage totals), Domovoi asks for a whole answer instead. The answer still arrives, with the usage totals the monthly budget needs.
- If it refuses `tools`, Domovoi stops offering them and rebuilds the run: it puts the host's read output in front of the model and tells it to answer from that output. Incident triage, follow-up questions and the general chat all do this.
- A refusal is handled once per capability, so a server cannot cause a retry loop. If the rebuilt answer cannot be produced, the provider fails and the chain moves on as usual.

Only a refusal of an optional field the request actually sent is treated this way. An invalid model, a context overflow or a malformed tool schema is an ordinary provider failure.

### Usage, estimates and reasoning

Provider-reported input and output tokens are used as they are. When a provider reports only part of its usage, Domovoi keeps the reported half and estimates the other from the request and answer content, including tool calls. When it reports nothing, both halves are estimated. An explicit reported zero stays a real zero.

An estimate is not a tokenizer count from the provider. It is an approximation based on the amount of text sent and received, so treat it as a guide to usage and cost, not as an invoice-accurate figure. Reported values are never adjusted to match an estimate.

Reasoning-heavy models may count hidden reasoning against the output allowance. Domovoi includes reasoning the provider exposes in its estimate. An answer whose tokens cannot be counted, or whose reasoning the provider redacted, is charged at its authorised output allowance, so a missing total never makes a billable request look free. Redacted reasoning content is never shown or stored.

### Output limits and the run budget

`triage.per_run.output_tokens` is the allowance for one model turn (default 8000, capped at 16000). If a model stops at that allowance before finishing, Domovoi does not accept the partial answer: it does not show it, does not run any tool call in it and does not add it to the conversation. It retries the turn with four times the allowance, up to the 16000 cap.

`triage.per_run.total_tokens` limits the output the whole run may ask for, including every normal turn, the growth retries and the report repair. It is optional; when unset, Domovoi calculates a default from the other settings (168,000 with defaults). Each request reserves its allowance against it before it is sent, and is then charged what the provider reports the model wrote (the whole allowance when the provider reports no usage). When what is left would no longer cover the answer, the model is told to answer with what it has read. Provider fallbacks and retries share one wall-clock deadline, `triage.per_run.seconds` (600 seconds by default).

## Coding-agent CLIs

The `cli` kind runs a program you already use, such as Claude Code or the Codex CLI, with its own login. Domovoi runs the program directly with an argument list and no shell. It sends one prompt with the incident context and reads the final answer. The CLI is given no tools.

```toml
[llm.secondary]
kind = "cli"
cli = { preset = "claude", command = "/usr/local/bin/claude" }
```

`command` must be an absolute path. The built-in presets start from these arguments:

| Preset | Arguments | Prompt | Answer |
| --- | --- | --- | --- |
| `claude` | `-p --output-format json --tools "" --strict-mcp-config --no-session-persistence` | standard input | the `result` field of the JSON output |
| `codex` | `exec --sandbox read-only --skip-git-repo-check -` | standard input | all of standard output |

> **Warning: check the flags against your CLI version.** CLIs change their flags between releases, and the presets are only starting points. Run `claude --help` or `codex exec --help` on the hub machine. Confirm the arguments ask for non-interactive print mode, a single turn, no tool use and, where the CLI supports it, machine-readable output. If anything differs, set `args`. A non-empty `args` replaces the preset's arguments completely:
>
> ```toml
> cli = { preset = "claude", command = "/usr/local/bin/claude", args = ["-p", "--output-format", "json", "--tools", ""] }
> ```

The CLI runs with an empty environment apart from what Domovoi sets for it. A CLI that fails, or runs past its time limit, counts as unavailable. Its error message is checked for credentials and cut to 300 characters before it is shown.

## Prices and cost

Each model call is priced from the strongest source that knows it:

1. **The cost the call reports.** OpenRouter and Requesty put the call's cost in its
   `usage`, a LiteLLM proxy sends it in the `x-litellm-response-cost` header, and the Claude
   CLI reports `total_cost_usd`. This is what the call was billed, so it wins.
2. **The provider's own price list.** For an OpenAI-compatible gateway that publishes
   prices in its model list (OpenRouter, Requesty, Vercel AI Gateway), the hub reads that
   list once a day.
3. **The public price list.** The Anthropic and OpenAI APIs publish no prices of their own,
   so the hub downloads LiteLLM's public list from GitHub once a day. Turn it off with
   `public_prices = false` under `[llm]`, or with **Download the public price list** in
   Settings → Models.
4. **Your backup price** on the model, in US dollars per million tokens:

```toml
price = { input_per_mtok_usd = 3.0, output_per_mtok_usd = 15.0, cache_read_per_mtok_usd = 0.3, cache_write_per_mtok_usd = 3.75 }
```

The lists are kept in the database, so a hub that cannot reach them keeps the last prices
it read. Each recorded call keeps which source priced it, and the usage card in Settings →
Models shows each model's current price and where it came from.

Prompt tokens read from or written to the provider's prompt cache are counted apart and
priced at their own rates when the source gives them; without one they cost what fresh
input costs. Anthropic counts cached tokens outside `input_tokens` and OpenAI-compatible
APIs inside `prompt_tokens`; the hub reads both so the prompt total is the same either way.

Without any price, the cost of a turn is unknown. Unknown cost is not the same as free: if
a model genuinely costs nothing and no list knows it, give it an explicit zero price.

When `monthly_budget_usd` is set, every provider in the chain — the primary, its fallbacks
and its fallback models — must be priced by one of the sources above before any request is
made, because a turn that cannot be priced cannot be counted. A provider with no price is
refused with a message naming it, and nothing is sent to it.

Without a monthly budget, turns from an unpriced provider still run. Their tokens are
counted and estimated, but their cost cannot be included in a monthly total.

A CLI provider is not inherently free. When it reports its cost, that is used; otherwise,
with a price, it is billed from its usage, and a partial usage report keeps the reported
half and estimates the other.

## Runs per hour

Triage answers at most `per_hour_runs` times an hour (6 by default), and keeps
`reserved_for_incidents` of them free for triage itself (2 by default, or one fewer than
the hour when that is smaller). Follow-up questions
(web and Discord) and the general chat count against the same hourly limit, but they may
only use it while more than `reserved_for_incidents` runs are left, so a few questions can
never push a new incident's triage out of the hour. When the hour is used up, triage waits
for the oldest run to leave it; a question or a chat says so at once, and the API answers
429 with a `Retry-After` header. One question counts as one run whatever the number of tool
calls its answer makes, and no model call starts without passing this check. The monthly
`monthly_budget_usd` is checked in the same place, before every model call, together with
the requirement that every provider has a price.

The hour is kept on disk, so restarting the hub, or saving settings (which restarts the
runtime), does not empty it. A repeat incident answered from the triage cache never takes a
run and never reads the monthly budget. If the limits cannot be read — the spending total or
the saved window — no model call is made at all: questions and chat answer 503, and triage
leaves the alert it already sent and tries again in a few minutes.

## Prompt size and call deadlines

Two limits bound each call beyond the run budget. `[triage.per_run] prompt_bytes` is the
largest prompt one call may send, 131072 bytes (128 KiB) by default; when a conversation grows
past it, older tool output is replaced by a short note and then the newest tool output is cut,
so the incident's opening context is never dropped. The opening context is limited to a quarter
of `prompt_bytes`, never below 8 KiB, and at most 32 KiB for an investigation, 40 KiB for a
follow-up and 24 KiB for a chat, so it is never trimmed away. `call_deadline` on a provider is the
longest one call may take in total, 5 minutes by default, even if it keeps streaming; a call
past it fails as a timeout and the chain moves on as for any other provider failure.

## Failures

A provider request is cut off after 120 seconds without any data; the timer restarts whenever data arrives, including streamed bytes. Connecting has a 10-second limit. Separately, one triage, follow-up or chat run has a total wall-clock deadline (`triage.per_run.seconds`, 600 seconds by default; a local model that reads a large prompt slowly needs the time) that no retry or provider fallback can extend. A failed turn is reported as one of:

| What happened | Treated as |
| --- | --- |
| HTTP 401 or 403 | the credentials were refused; check the key |
| HTTP 429 | rate limited, waiting as long as `retry-after` says |
| HTTP 408, 5xx or 529, a timeout, or no connection | the provider is unavailable for now |
| A body Domovoi cannot read | an invalid response, quoted in short |
| The server refuses an optional field | retried without that field; only a failure if the rebuilt request also fails |

API keys never appear in logs, errors or the web UI. When a model fails, triage tries its provider's fallback models, then the other provider and its fallback models, and posts the incident without a report only when every one of them failed. Follow-up questions and chat report the same per-provider reasons.
