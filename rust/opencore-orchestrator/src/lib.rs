//! Orchestration facade combining installation and launch preparation crates.

pub use opencore_install::*;
pub use opencore_launch_prepare::*;
pub use opencore_orchestrator_types::*;

#[cfg(test)]
#[path = "orchestrator_tests.rs"]
mod tests;
