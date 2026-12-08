//! Automatic background-tab suspension: triggers, rules, and the resource
//! monitor that feeds them.

pub mod monitor;
pub mod policy;

pub use monitor::{ResourceMonitor, SystemPressure};
pub use policy::{SuspendOutcome, SuspendReason, SuspensionPolicy};
