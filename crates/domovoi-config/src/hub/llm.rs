//! `[llm]` and `[triage]` in `hub.toml`.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use url::Url;

use crate::duration::Duration;
use crate::secret::Secret;

/// `[llm]`.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LlmSection {
    /// The provider tried first. Required when triage is enabled.
    #[serde(default)]
    pub primary: Option<LlmProvider>,
    /// A fallback used when the primary fails. Optional.
    #[serde(default)]
    pub secondary: Option<LlmProvider>,
    /// Download the public LiteLLM price list from GitHub once a day, to price models whose
    /// provider lists no prices, such as the Anthropic and OpenAI APIs. A provider's own
    /// prices and a cost the call reports come first; `price` is the last resort. Default
    /// `true`.
    #[serde(default = "default_public_prices")]
    pub public_prices: bool,
}

impl Default for LlmSection {
    fn default() -> Self {
        Self {
            primary: None,
            secondary: None,
            public_prices: default_public_prices(),
        }
    }
}

fn default_public_prices() -> bool {
    true
}

/// `[llm.primary]` or `[llm.secondary]`.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LlmProvider {
    /// Which adapter talks to the model.
    pub kind: LlmKind,
    /// Model name. Required for `anthropic` and `openai_compatible`.
    #[serde(default)]
    pub model: Option<String>,
    /// Models of the same provider tried in order when `model` fails. Optional.
    #[serde(default)]
    pub fallback_models: Vec<String>,
    /// API base URL. Required for `openai_compatible`; optional for `anthropic`.
    #[serde(default)]
    pub base_url: Option<Url>,
    /// API key. Required for `anthropic`.
    #[serde(default)]
    pub api_key: Option<Secret>,
    /// How to run a local CLI. Required for `cli`.
    #[serde(default)]
    pub cli: Option<CliConfig>,
    /// The price used when the call reports no cost and no price list knows the model, in
    /// dollars per million tokens. Optional.
    #[serde(default)]
    pub price: Option<Price>,
    /// The longest the model may stay silent, such as `2m`. Answers are streamed, so the
    /// clock restarts with every token; it covers loading and reading the prompt too. For
    /// `cli` it is the whole run. Default `2m`.
    #[serde(default)]
    pub timeout: Option<Duration>,
    /// The longest one model call may take in total, such as `5m`, even while it keeps
    /// streaming. Default `5m`.
    #[serde(default)]
    pub call_deadline: Option<Duration>,
}

/// The kind of language model adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LlmKind {
    /// The Anthropic Messages API.
    Anthropic,
    /// Any server speaking the OpenAI chat completions API.
    OpenaiCompatible,
    /// A local command-line tool.
    Cli,
}

/// `cli = { .. }` on an LLM provider.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CliConfig {
    /// A known tool whose arguments Domovoi supplies. Set this or `command`.
    #[serde(default)]
    pub preset: Option<CliPreset>,
    /// Absolute path of the program to run instead of a preset's default.
    #[serde(default)]
    pub command: Option<PathBuf>,
    /// Arguments that replace the preset's own when not empty. Check them against the
    /// installed CLI's `--help`.
    #[serde(default)]
    pub args: Vec<String>,
}

/// A known LLM command-line tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CliPreset {
    /// Claude Code.
    Claude,
    /// OpenAI Codex CLI.
    Codex,
}

/// `price = { .. }`: what a provider charges, in US dollars per million tokens.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Price {
    /// Dollars per million input tokens.
    pub input_per_mtok_usd: f64,
    /// Dollars per million output tokens.
    pub output_per_mtok_usd: f64,
    /// Dollars per million prompt tokens read from the provider's cache. Optional; the
    /// input price when unset.
    #[serde(default)]
    pub cache_read_per_mtok_usd: Option<f64>,
    /// Dollars per million prompt tokens written to the provider's cache. Optional; the
    /// input price when unset.
    #[serde(default)]
    pub cache_write_per_mtok_usd: Option<f64>,
}

/// `[triage]`.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TriageSection {
    /// Whether new incidents are triaged automatically. Automatic investigation also needs
    /// `[orchestration] enabled`. Default `false`.
    #[serde(default)]
    pub enabled: bool,
    /// Triage runs at the same time, and questions and chat at the same time. With
    /// `[orchestration] enabled` investigations are limited by `[orchestration] max_running`
    /// instead. Default 2.
    #[serde(default = "default_concurrency")]
    pub concurrency: u8,
    /// Limits for a single run.
    #[serde(default)]
    pub per_run: TriageLimits,
    /// Runs started per hour at most. Default 6. At least 1 while triage is enabled; turn
    /// triage off with `enabled = false` instead of setting 0.
    #[serde(default = "default_per_hour_runs")]
    pub per_hour_runs: u32,
    /// Runs the hour always keeps free for triage: questions and chat may not use these
    /// last runs of the hour. When set it must be less than `per_hour_runs`. When omitted
    /// it is 2, or one fewer than `per_hour_runs` when that is smaller. Ignored when
    /// `per_hour_runs` is 0.
    #[serde(default)]
    pub reserved_for_incidents: Option<u32>,
    /// Spending cap per calendar month, in US dollars. Optional.
    #[serde(default)]
    pub monthly_budget_usd: Option<f64>,
    /// Days a triage report is reused for the same evidence. Default 7.
    #[serde(default = "default_cache_days")]
    pub cache_days: u32,
}

impl Default for TriageSection {
    fn default() -> Self {
        Self {
            enabled: false,
            concurrency: default_concurrency(),
            per_run: TriageLimits::default(),
            per_hour_runs: default_per_hour_runs(),
            reserved_for_incidents: None,
            monthly_budget_usd: None,
            cache_days: default_cache_days(),
        }
    }
}

impl TriageSection {
    /// The runs of the hour that questions and chat may not use: the configured value, or
    /// a default that always leaves the hour at least one run for triage.
    pub fn runs_reserved_for_incidents(&self) -> u32 {
        self.reserved_for_incidents.unwrap_or_else(|| {
            default_reserved_for_incidents().min(self.per_hour_runs.saturating_sub(1))
        })
    }
}

/// `per_run = { .. }` in `[triage]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TriageLimits {
    /// Tool calls per run. Default 15.
    #[serde(default = "default_tool_calls")]
    pub tool_calls: u16,
    /// Wall-clock seconds per run, covering every model call, tool call and provider
    /// fallback. Default 600, so a local model that reads a large prompt slowly can finish;
    /// a run that passes it fails with the limit named.
    #[serde(default = "default_run_seconds")]
    pub seconds: u32,
    /// Output tokens per model turn. Default 8000, clamped to the supported maximum of
    /// 16000. It also caps a reasoning model's reasoning, so a turn that runs out of room
    /// before finishing its answer is retried with four times as much, up to the maximum,
    /// and later turns of that model start at what it needed until the settings change.
    #[serde(default = "default_output_tokens")]
    pub output_tokens: u32,
    /// Output tokens one run may ask for in total: every normal turn (`tool_calls + 1`),
    /// one turn retried all the way to the supported maximum, and the report repair
    /// retried the same way. Optional; that sum is the default. Each request holds what it
    /// may write before it is sent and is charged what the model reported writing (all of
    /// it when nothing is reported), so the run cannot exceed it. Room for the final answer
    /// is kept inside it.
    #[serde(default)]
    pub total_tokens: Option<u32>,
    /// Largest prompt sent in one model call, in bytes. Old tool results are shortened
    /// first to fit. Default 131072 (128 KiB).
    #[serde(default = "default_prompt_bytes")]
    pub prompt_bytes: u32,
}

impl Default for TriageLimits {
    fn default() -> Self {
        Self {
            tool_calls: default_tool_calls(),
            seconds: default_run_seconds(),
            output_tokens: default_output_tokens(),
            total_tokens: None,
            prompt_bytes: default_prompt_bytes(),
        }
    }
}

fn default_concurrency() -> u8 {
    2
}
fn default_per_hour_runs() -> u32 {
    6
}
fn default_reserved_for_incidents() -> u32 {
    2
}
fn default_cache_days() -> u32 {
    7
}
fn default_tool_calls() -> u16 {
    15
}
/// The default `[triage] per_run.seconds`.
pub const DEFAULT_RUN_SECONDS: u32 = 600;

fn default_run_seconds() -> u32 {
    DEFAULT_RUN_SECONDS
}
fn default_output_tokens() -> u32 {
    8000
}
fn default_prompt_bytes() -> u32 {
    131_072
}
