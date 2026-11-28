//! Integration tests for the read operations: the tools, the dispatcher and its gate.
#![cfg(unix)]

#[cfg(test)]
mod container_restart;
#[cfg(test)]
mod disk;
#[cfg(test)]
mod gate;
#[cfg(test)]
mod kernel;
#[cfg(test)]
mod net;
#[cfg(test)]
mod smart;
#[cfg(test)]
mod support;
