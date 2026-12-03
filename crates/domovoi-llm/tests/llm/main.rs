//! LLM adapters against wiremock servers and a fake process executor.

#[cfg(test)]
mod anthropic;
#[cfg(test)]
mod cli;
#[cfg(test)]
mod cost;
#[cfg(test)]
mod deadline;
#[cfg(test)]
mod errors;
#[cfg(test)]
mod live;
#[cfg(test)]
mod models;
#[cfg(test)]
mod openai;
#[cfg(test)]
mod streaming;
#[cfg(test)]
mod support;
