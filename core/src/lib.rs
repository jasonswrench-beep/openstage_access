// SPDX-License-Identifier: Apache-2.0
//! OpenStage Access without its window: the list of files, the checks, the repaired copies and the reports.
//!
//! The rules and the repairs are the suite's engine's (`openstage-a11y`, in openstage-core). Nothing here checks or
//! repairs by itself, nothing here uses a network, and no file that was opened is ever written to.

pub mod files;
pub mod report;
pub mod session;
pub mod views;
#[cfg(windows)]
pub mod word;

/// The program's version, for its reports.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
