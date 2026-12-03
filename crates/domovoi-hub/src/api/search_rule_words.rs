//! The words a policy rule is found by. They are the words the Policy page shows for it
//! ("Changing packages", "Starting and stopping services"), so what the owner reads on screen is
//! what finds the rule, with the stored keys (`package.manage`) kept as keys for those who know them.

use super::dto_policy_rule::{HostScopeDto, PolicyCapabilityDto, RuleDto, TargetsDto};
use super::search_sources::Context;

/// The words of a rule: its title as the page says it, its keys, and its context.
pub(super) struct RuleWords {
    /// What the rule covers, in the page's words.
    pub title: String,
    /// The stored capability, contract words and the named targets.
    pub keys: String,
    /// Where it applies and what it lets Domovoi do.
    pub context: String,
}

fn effect_words(effect: &str) -> String {
    match effect {
        "read" => "Anything that only looks".to_owned(),
        "mutate" => "Any change".to_owned(),
        "contain" => "Any containment".to_owned(),
        "destructive" => "Anything destructive".to_owned(),
        other => format!("Effect {other}"),
    }
}

fn category_words(category: &str) -> String {
    let words = match category {
        "unit.lifecycle" => "Starting and stopping services",
        "unit.observe" => "Looking at services",
        "container.lifecycle" => "Starting and stopping containers",
        "container.observe" => "Looking at containers",
        "firewall.contain" => "Blocking network sources",
        "firewall.observe" => "Looking at firewall blocks",
        "package.manage" => "Changing packages",
        "package.observe" => "Looking at packages",
        "skill.read" => "Skills that only look",
        "skill.mutate" => "Skills that change things",
        "skill.destructive" => "Destructive skills",
        "host.observe" => "Looking at the host",
        "disk.observe" => "Looking at disks",
        "network.observe" => "Looking at the network",
        "knowledge.observe" => "Reading what Domovoi knows",
        other => return format!("Actions in {other}"),
    };
    words.to_owned()
}

/// The words `rule` is found by.
pub(super) fn rule_words(rule: &RuleDto, ctx: &Context) -> RuleWords {
    let (covers, code) = match &rule.capability {
        PolicyCapabilityDto::Any => ("Any action".to_owned(), "everything".to_owned()),
        PolicyCapabilityDto::Effect { effect } => (effect_words(effect), effect.clone()),
        PolicyCapabilityDto::Category { category } => (category_words(category), category.clone()),
        // A contract is shown by its catalogue title, which only hosts know; its own words
        // ("unit.restart" as "unit restart") still find it.
        PolicyCapabilityDto::Contract { contract } => {
            (contract.clone(), contract.replace('.', " "))
        }
    };
    let host = match &rule.host {
        HostScopeDto::All => "all hosts".to_owned(),
        HostScopeDto::Host { host_id } => {
            host_id.parse().map(|id| ctx.name(id)).unwrap_or_default()
        }
    };
    let targets = match &rule.targets {
        TargetsDto::Any => String::new(),
        TargetsDto::Exact { names } => names.join(" "),
    };
    let outcome = match rule.outcome.as_str() {
        "allow" => "does it on its own allow",
        "require_approval" => "asks you first approval",
        _ if rule.locked => "never locked deny",
        _ => "never deny",
    };
    RuleWords {
        title: covers,
        keys: format!("{code} {targets}"),
        context: format!("{host} rule policy {outcome}"),
    }
}
