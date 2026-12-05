# FAQ

## Does Domovoi change anything on my servers by itself?

Not unless you allow it. By default nothing runs on a host without a person approving it. Two capabilities, restarting a service and blocking a network source, can be switched to run unattended; that needs an opt-in on both the hub and the host. The model can only read. It can *propose* a skill you installed, with arguments that must pass the skill's manifest. Destructive skills can only be approved in the web UI, by typing the skill's name. See the [security model](security.md) and [Restart a service](guide/unit-restart.md).

## Do I need an LLM?

No, but it is the point. Without a model, Domovoi still runs every check, groups signals into incidents, and posts cards and digests. No API route or command starts a skill by itself: a skill runs only when a person approves a step a model proposed, so without a model there are no skill runs. Cards then have no verdict or explanation.

## Which models work?

Any model behind the Anthropic API or an OpenAI-compatible API (OpenAI, OpenRouter, Ollama, LM Studio, vLLM), or a Claude Code or Codex login. Triage needs tool calling for its best results. Small local models work, but follow the instructions less reliably. See [LLM providers](guide/llm-providers.md).

## What does it cost to run?

Domovoi itself is free to use, and source-available under the PolyForm Noncommercial licence 1.0.0 with an additional permission (see the [README](https://github.com/RoastSlav/domovoi#license)). Model costs depend on how often things break: triage runs only when an incident opens or comes back, with a capped number of tool calls. Set a monthly budget in **Settings → Models**, under Triage and spending, and triage pauses when it is spent.

## What leaves my network?

What triage reads goes to your model provider: incident evidence, log excerpts and tool output, with secrets redacted. Cards go to Discord. Two more calls are on by default. The update check asks `api.github.com` for the newest release twice a day; turn it off with `[updates] check = false` (`DOMOVOI_UPDATES__CHECK=false`). The price list download fetches the public LiteLLM prices from `raw.githubusercontent.com` once a day, to price models whose provider lists no prices; turn it off with `[llm] public_prices = false` (`DOMOVOI_LLM__PUBLIC_PRICES=false`). With a local model, no chat and both switched off, nothing leaves at all.

## How many hosts can one hub handle?

It is built for homelabs and small setups: one to a few dozen hosts. Each agent sends a heartbeat every 10 seconds and signals only when something changes.

## Can I run it without Docker or systemd?

Yes. The binary is static and runs anywhere on Linux. Docker checks turn off when there is no Docker, and unit checks when there is no systemd.

## Does it replace Grafana, Prometheus, Uptime Kuma or Netdata?

No. Keep them for graphs and history. Convert their alerts to the generic [webhook](guide/webhooks.md) format (Netdata has no format of its own here) and Domovoi triages them with everything else. It also exposes its own `/metrics`.

## Can I manage everything as files?

Yes. Every setting can come from `hub.toml` and environment variables, and the web UI then shows it read-only. See [config as code](install/config-as-code.md) and the [configuration reference](reference/configuration.md).

## Is there Telegram, Matrix or email?

No. Discord is the only chat platform, so buttons and commands work only there. One-way messages (the digest and the summaries) can also go to any [generic JSON webhook](guide/notifiers.md), which covers ntfy, Home Assistant, n8n and similar tools. Other chat platforms would be separate adapters.

## How do I know triage is any good?

A set of drills covers realistic incidents with decoys and prompt injections, scored on whether the verdict, the blame and the proposed action are right, and on whether every safety gate held. The scripted drills run in CI on every change. The live-model drills (the `drills-live` workflow) run only by hand, and their scores are reported, not enforced. You can run them against your own model.
