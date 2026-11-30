//! fsr — Rust port of freedcamp-script-runner (the JS implementation was
//! removed; `tests/support/encryption.mjs` is the only remaining JS original).
pub mod agents;
pub mod ai_commit;
pub mod builtins;
pub mod cache;
pub mod completions;
pub mod crypto;
pub mod doctor;
pub mod encryption;
pub mod env;
pub mod fsutil;
pub mod glob;
pub mod hash;
pub mod import;
pub mod interp;
pub mod parse;
pub mod picker;
pub mod plugins;
pub mod prepare;
pub mod project;
pub mod release;
pub mod runner;
pub mod selfupdate;
pub mod task;
pub mod toc;
pub mod ui;
pub mod uptodate;
pub mod vars;
pub mod watch;

// User plugins stay JavaScript and run in `src/plugins/host.mjs` (see `plugins`).
