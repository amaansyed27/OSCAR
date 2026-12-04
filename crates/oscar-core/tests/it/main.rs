//! Every oscar-core integration test in one binary, so a change links once instead of
//! once per file. Filter as before: `cargo test -p oscar-core --test it model_fixes`.
#[path = "../common/mod.rs"]
mod common;

mod accounts;
mod actions;
mod automations;
mod automations_describe;
mod companion;
mod continuity;
mod custom_endpoints;
mod fallback;
mod filing;
mod harness;
mod live_box;
mod live_chain;
mod live_connectors;
mod live_google;
mod live_memory;
mod live_reasoning;
mod live_search;
mod live_usage;
mod making;
mod market;
mod mcp;
mod memory_truth;
mod model_checks;
mod model_fixes;
mod platform;
mod projects;
mod reasoning_levels;
mod recall_vectors;
mod relays;
mod skills;
mod thinking_generic;
mod usage;
mod work;
