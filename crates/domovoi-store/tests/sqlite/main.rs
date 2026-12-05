//! The SQLite store: every shared repository contract, and what SQLite guarantees beyond
//! them.

#[cfg(test)]
#[cfg(test)]
mod admin;
#[cfg(test)]
mod audit;
#[cfg(test)]
mod audit_chain;
#[cfg(test)]
mod audit_inspect;
#[cfg(test)]
mod backup;
#[cfg(test)]
mod backup_logging;
#[cfg(test)]
mod baseline;
#[cfg(test)]
mod batch_reads;
#[cfg(test)]
mod commit_cost;
#[cfg(test)]
mod common;
#[cfg(test)]
mod compat;
#[cfg(test)]
mod concurrency;
#[cfg(test)]
mod containment;
#[cfg(test)]
mod contracts;
#[cfg(test)]
mod conversations;
#[cfg(test)]
mod durability;
#[cfg(test)]
mod experience;
#[cfg(test)]
mod filtered_lists;
#[cfg(test)]
mod helper_trust;
#[cfg(test)]
mod install;
#[cfg(test)]
mod journal_feed;
#[cfg(test)]
mod knowledge;
#[cfg(test)]
mod metric_samples;
#[cfg(test)]
mod migrations;
#[cfg(test)]
mod notifier_events;
#[cfg(test)]
mod operations;
#[cfg(test)]
mod paging;
#[cfg(test)]
mod policy;
#[cfg(test)]
mod purge;
#[cfg(test)]
mod restore;
#[cfg(test)]
mod search;
#[cfg(test)]
mod signals;
#[cfg(test)]
mod uow;
