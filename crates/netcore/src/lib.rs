//! OS-independent core of NetWarden: units, rules, traffic accounting and the
//! [`backend::NetBackend`] trait that each operating system implements.

pub mod backend;
pub mod doctor;
pub mod engine;
pub mod fsuser;
pub mod ledger;
pub mod meter;
pub mod priority;
pub mod rules;
pub mod shaper;
pub mod units;
pub mod zones;

pub use backend::{AppIcon, BackendStatus, ConnInfo, FeatureState, NetBackend, NullBackend, PollResult, ProcInfo, Proto, TrafficSample};
pub use engine::{AppStats, Engine};
pub use ledger::DailyLedger;
pub use rules::{app_key, AppKey, AppPolicy, Dir, CapacityMode, FwAction, Policy, Priority, PrioritySettings, Rule, RuleKind, RuleSet};
pub use units::ByteUnit;
