//! What the automations remember from one run to the next, out of their graph. Each write
//! holds its own condition: two runs at the same moment are never counted as one.
pub mod cooldowns;
pub mod member_runs;
pub mod variables;
