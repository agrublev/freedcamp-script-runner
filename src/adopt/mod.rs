//! Adoption: bring package.json projects onto fscripts.md (`fsr init`,
//! `fsr sync`, the bare-`fsr` nudge) and the machine-readable task list
//! editors, CI and the MCP server read.

pub mod init;
pub mod listing;
pub mod nudge;
pub mod pkg;
pub mod sync;

pub use init::{InitOpts, cmd_init, cmd_sync};
