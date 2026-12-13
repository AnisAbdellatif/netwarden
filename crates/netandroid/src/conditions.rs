use crate::NetCore;
use netcore::ledger::{local_day, RETENTION_DAYS};
use netcore::{AppPolicy, DailyLedger, Engine, Policy};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(uniffi::Enum, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetKind {
    Wifi,
    Cellular,
    Other,
    #[default]
    Offline,
}

#[derive(uniffi::Record, Clone, Debug, Serialize, Deserialize)]
pub struct DeviceContext {
    pub network: NetKind,
    pub roaming: bool,
    pub screen_on: bool,
    pub foreground_package: Option<String>,
    pub utc_offset_minutes: i32,
}

impl Default for DeviceContext {
    fn default() -> Self {
        Self {
            network: NetKind::Offline,
            roaming: false,
            screen_on: true,
            foreground_package: None,
            utc_offset_minutes: 0,
        }
    }
}

#[derive(uniffi::Enum, Clone, Copy, Debug, Serialize, Deserialize)]
pub enum BudgetPeriod {
    Daily,
    Monthly { reset_day: u8 },
}

#[derive(uniffi::Enum, Clone, Debug, Serialize, Deserialize)]
pub enum Trigger {
    Network {
        kind: NetKind,
    },
    Roaming,
    Until {
        unix_secs: u64,
    },
    Schedule {
        days_mask: u8,
        start_minute: u16,
        end_minute: u16,
    },
    ScreenOff,
    Background,
    Budget {
        period: BudgetPeriod,
        bytes: u64,
    },
}

#[derive(uniffi::Enum, Clone, Debug, Serialize, Deserialize)]
pub enum CondAction {
    Block,
    Limit { down: Option<u32>, up: Option<u32> },
}

#[derive(uniffi::Record, Clone, Debug, Serialize, Deserialize)]
pub struct CondRule {
    pub id: u64,
    pub key: String,
    pub name: String,
    pub package_name: String,
    pub action: CondAction,
    pub trigger: Trigger,
    pub enabled: bool,
}

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct CondStore {
    #[serde(default)]
    pub(crate) rules: Vec<CondRule>,
    #[serde(default)]
    pub(crate) next_id: u64,
}

impl CondStore {
    pub(crate) fn load(dir: &Path) -> std::io::Result<Self> {
        match std::fs::read_to_string(dir.join("conditions.json")) {
            Ok(text) => Ok(serde_json::from_str(&text)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    pub(crate) fn save(&self, engine: &mut Engine) {
        let write = || -> std::io::Result<()> {
            let dir = engine.config_dir();
            std::fs::create_dir_all(dir)?;
            let tmp = dir.join("conditions.json.tmp");
            std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
            std::fs::rename(tmp, dir.join("conditions.json"))
        };
        if let Err(e) = write() {
            engine.last_error = Some(format!("Cannot save conditions: {e}"));
        }
    }
}

#[derive(uniffi::Record)]
pub struct DayUsage {
    pub day_start_unix: i64,
    pub down: u64,
    pub up: u64,
}

#[derive(uniffi::Record)]
pub struct BudgetStatus {
    pub rule_id: u64,
    pub key: String,
    pub name: String,
    pub used: u64,
    pub limit: u64,
    pub period_start_unix: i64,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn offset(ctx: &DeviceContext) -> i64 {
    i64::from(ctx.utc_offset_minutes) * 60
}

fn signed_unix(now: u64) -> i64 {
    i64::try_from(now).unwrap_or(i64::MAX)
}

fn midnight(day: i32, offset: i64) -> i64 {
    i64::from(day) * 86_400 - offset
}

// Gregorian calendar arithmetic in eras of 400 years, relative to 1970-01-01.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let y = year.rem_euclid(400);
    let m = if month > 2 { month - 3 } else { month + 9 };
    era * 146_097 + y * 365 + y / 4 - y / 100 + (153 * m + 2) / 5 + day - 1 - 719_468
}

fn civil_from_days(day: i32) -> (i64, i64, i64) {
    let z = i64::from(day) + 719_468;
    let era = z.div_euclid(146_097);
    let d = z.rem_euclid(146_097);
    let y = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
    let doy = d - (365 * y + y / 4 - y / 100);
    let m = (5 * doy + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    (
        era * 400 + y + i64::from(month <= 2),
        month,
        doy - (153 * m + 2) / 5 + 1,
    )
}

fn period_start(period: BudgetPeriod, today: i32) -> Option<i32> {
    match period {
        BudgetPeriod::Daily => Some(today),
        BudgetPeriod::Monthly { reset_day } if (1..=28).contains(&reset_day) => {
            let reset_day = i64::from(reset_day);
            let (mut year, mut month, date) = civil_from_days(today);
            if date < reset_day {
                month -= 1;
                if month == 0 {
                    month = 12;
                    year -= 1;
                }
            }
            i32::try_from(days_from_civil(year, month, reset_day)).ok()
        }
        BudgetPeriod::Monthly { .. } => None,
    }
}

fn budget_usage(
    period: BudgetPeriod,
    key: &str,
    today: i32,
    ledger: &DailyLedger,
) -> Option<(i32, u64)> {
    let start = period_start(period, today)?;
    let (down, up) = ledger.sum(Some(key), start, today);
    Some((start, down.saturating_add(up)))
}

fn is_active(rule: &CondRule, ctx: &DeviceContext, now: u64, ledger: &DailyLedger) -> bool {
    if !rule.enabled {
        return false;
    }
    match rule.trigger {
        Trigger::Network { kind } => ctx.network == kind,
        Trigger::Roaming => ctx.roaming,
        Trigger::Until { unix_secs } => now < unix_secs,
        Trigger::Schedule {
            days_mask,
            start_minute,
            end_minute,
        } => {
            if start_minute >= 1440 || end_minute >= 1440 {
                return false;
            }
            let local = signed_unix(now).saturating_add(offset(ctx));
            let minute = (local.rem_euclid(86_400) / 60) as u16;
            let weekday = (local.div_euclid(86_400) + 3).rem_euclid(7);
            let selected = |weekday| days_mask & (1u8 << weekday) != 0u8;
            if end_minute < start_minute && minute < end_minute {
                selected((weekday + 6) % 7)
            } else {
                selected(weekday)
                    && minute >= start_minute
                    && (end_minute < start_minute || minute < end_minute)
            }
        }
        Trigger::ScreenOff => !ctx.screen_on,
        Trigger::Background => {
            !ctx.screen_on
                || ctx
                    .foreground_package
                    .as_ref()
                    .is_some_and(|p| netcore::app_key(p) != rule.key)
        }
        Trigger::Budget { period, bytes } => {
            let today = local_day(signed_unix(now), offset(ctx));
            budget_usage(period, &rule.key, today, ledger).is_some_and(|(_, used)| used >= bytes)
        }
    }
}

impl NetCore {
    // When taking multiple locks, acquire the engine lock first.
    pub(crate) fn reevaluate(&self, engine: &mut Engine) {
        let now = now_unix();
        let mut store = self.conditions.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = self.context.lock().unwrap_or_else(|e| e.into_inner());
        let before = store.rules.len();
        store.rules.retain(
            |rule| !matches!(rule.trigger, Trigger::Until { unix_secs } if now >= unix_secs),
        );
        if store.rules.len() != before {
            store.save(engine);
        }

        let mut apps = BTreeMap::new();
        for rule in store
            .rules
            .iter()
            .filter(|r| is_active(r, &ctx, now, &engine.ledger))
        {
            let app = apps.entry(&rule.key).or_insert_with(|| AppPolicy {
                key: rule.key.clone(),
                path: engine.path_name(&rule.key).0,
                deny_in: false,
                deny_out: false,
                limit_in: None,
                limit_out: None,
            });
            match rule.action {
                CondAction::Block => {
                    app.deny_in = true;
                    app.deny_out = true;
                }
                CondAction::Limit { down, up } => {
                    app.limit_in = app.limit_in.into_iter().chain(down).min();
                    app.limit_out = app.limit_out.into_iter().chain(up).min();
                }
            }
        }
        let overlay = Policy {
            apps: apps.into_values().collect(),
        };
        if engine.overlay != overlay {
            engine.overlay = overlay;
            engine.apply_policy();
        }
    }

    fn edit_conditions(&self, edit: impl FnOnce(&mut CondStore, &Engine)) {
        let mut engine = self.lock();
        {
            let mut store = self.conditions.lock().unwrap_or_else(|e| e.into_inner());
            edit(&mut store, &engine);
            store.save(&mut engine);
        }
        self.reevaluate(&mut engine);
    }
}

#[uniffi::export]
impl NetCore {
    pub fn set_context(&self, ctx: DeviceContext) {
        let mut engine = self.lock();
        engine.utc_offset_secs = offset(&ctx);
        *self.context.lock().unwrap_or_else(|e| e.into_inner()) = ctx;
        self.reevaluate(&mut engine);
    }

    pub fn cond_rules(&self, key: Option<String>) -> Vec<CondRule> {
        self.conditions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .rules
            .iter()
            .filter(|rule| key.as_ref().is_none_or(|key| key == &rule.key))
            .cloned()
            .collect()
    }

    pub fn add_cond_rule(&self, key: String, action: CondAction, trigger: Trigger) -> u64 {
        let block = matches!(action, CondAction::Block);
        let mut id = 0;
        self.edit_conditions(|store, engine| {
            let (package_name, name) = engine.path_name(&key);
            store.next_id = store
                .next_id
                .max(store.rules.iter().map(|r| r.id).max().unwrap_or(0));
            let Some(next) = store.next_id.checked_add(1) else {
                return;
            };
            store.next_id = next;
            id = next;
            store.rules.push(CondRule {
                id,
                key,
                name,
                package_name,
                action,
                trigger,
                enabled: true,
            });
        });
        if block && id != 0 {
            // Like a manual block: a conditional one only applies with the blocker on.
            crate::ensure_blocker_on(&mut self.lock());
        }
        id
    }

    pub fn set_cond_rule_enabled(&self, id: u64, enabled: bool) {
        self.edit_conditions(|store, _| {
            if let Some(rule) = store.rules.iter_mut().find(|r| r.id == id) {
                rule.enabled = enabled;
            }
        });
    }

    pub fn remove_cond_rule(&self, id: u64) {
        self.edit_conditions(|store, _| store.rules.retain(|rule| rule.id != id));
    }

    pub fn active_cond_rule_ids(&self) -> Vec<u64> {
        let engine = self.lock();
        let store = self.conditions.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = self.context.lock().unwrap_or_else(|e| e.into_inner());
        let now = now_unix();
        store
            .rules
            .iter()
            .filter(|r| is_active(r, &ctx, now, &engine.ledger))
            .map(|r| r.id)
            .collect()
    }

    /// Oldest first, capped at the ledger's retention window.
    pub fn daily_usage(&self, key: Option<String>, days: u32) -> Vec<DayUsage> {
        if days == 0 {
            return Vec::new();
        }
        let engine = self.lock();
        let offset = engine.utc_offset_secs;
        let today = local_day(signed_unix(now_unix()), offset);
        let from = today.saturating_sub(days.min(RETENTION_DAYS as u32) as i32 - 1);
        engine
            .ledger
            .series(key.as_deref(), from, today)
            .into_iter()
            .map(|(day, down, up)| DayUsage {
                day_start_unix: midnight(day, offset),
                down,
                up,
            })
            .collect()
    }

    pub fn budget_status(&self) -> Vec<BudgetStatus> {
        let engine = self.lock();
        let offset = engine.utc_offset_secs;
        let today = local_day(signed_unix(now_unix()), offset);
        let store = self.conditions.lock().unwrap_or_else(|e| e.into_inner());
        store
            .rules
            .iter()
            .filter_map(|rule| {
                let Trigger::Budget { period, bytes } = rule.trigger else {
                    return None;
                };
                if !rule.enabled {
                    return None;
                }
                let (start, used) = budget_usage(period, &rule.key, today, &engine.ledger)?;
                Some(BudgetStatus {
                    rule_id: rule.id,
                    key: rule.key.clone(),
                    name: rule.name.clone(),
                    used,
                    limit: bytes,
                    period_start_unix: midnight(start, offset),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(trigger: Trigger) -> CondRule {
        CondRule {
            id: 1,
            key: "app".into(),
            name: "App".into(),
            package_name: "app".into(),
            action: CondAction::Block,
            trigger,
            enabled: true,
        }
    }

    fn active(trigger: Trigger, ctx: &DeviceContext, now: u64) -> bool {
        is_active(&rule(trigger), ctx, now, &DailyLedger::default())
    }

    #[test]
    fn network_and_roaming_follow_context() {
        let mut ctx = DeviceContext::default();
        for kind in [
            NetKind::Offline,
            NetKind::Wifi,
            NetKind::Cellular,
            NetKind::Other,
        ] {
            ctx.network = kind;
            assert!(active(Trigger::Network { kind }, &ctx, 0));
            assert_eq!(
                active(
                    Trigger::Network {
                        kind: NetKind::Wifi
                    },
                    &ctx,
                    0
                ),
                kind == NetKind::Wifi
            );
        }
        assert!(!active(Trigger::Roaming, &ctx, 0));
        ctx.roaming = true;
        assert!(active(Trigger::Roaming, &ctx, 0));
    }

    #[test]
    fn screen_and_background_fail_open_when_foreground_unknown() {
        let mut ctx = DeviceContext::default();
        assert!(!active(Trigger::ScreenOff, &ctx, 0));
        assert!(!active(Trigger::Background, &ctx, 0));
        ctx.foreground_package = Some("app".into());
        assert!(!active(Trigger::Background, &ctx, 0));
        ctx.foreground_package = Some("other".into());
        assert!(active(Trigger::Background, &ctx, 0));
        ctx.foreground_package = None;
        ctx.screen_on = false;
        assert!(active(Trigger::Background, &ctx, 0));
        assert!(active(Trigger::ScreenOff, &ctx, 0));
        let mut disabled = rule(Trigger::ScreenOff);
        disabled.enabled = false;
        assert!(!is_active(&disabled, &ctx, 0, &DailyLedger::default()));
    }

    #[test]
    fn background_trigger_matches_package_case_insensitively() {
        let mut r = rule(Trigger::Background);
        r.key = "com.slack".into();
        r.package_name = "com.slack".into();
        let mut ctx = DeviceContext::default();
        ctx.foreground_package = Some("com.Slack".into());
        assert!(!is_active(&r, &ctx, 0, &DailyLedger::default()));
        ctx.foreground_package = Some("com.Other".into());
        assert!(is_active(&r, &ctx, 0, &DailyLedger::default()));
    }

    #[test]
    fn schedule_uses_local_weekday_and_previous_day_for_wrap() {
        let ctx = DeviceContext {
            utc_offset_minutes: 60,
            ..DeviceContext::default()
        };
        let thursday = 1 << 3;
        let schedule = |start_minute, end_minute| Trigger::Schedule {
            days_mask: thursday,
            start_minute,
            end_minute,
        };
        assert!(!active(schedule(60, 120), &ctx, 86_400 - 3601));
        assert!(active(schedule(60, 120), &ctx, 0));
        assert!(!active(schedule(60, 120), &ctx, 3600));
        assert!(!active(schedule(60, 120), &ctx, 86_400));
        assert!(active(schedule(1320, 120), &ctx, 21 * 3600));
        assert!(active(schedule(1320, 120), &ctx, 86_400));
        assert!(!active(schedule(1320, 120), &ctx, 86_400 + 3600));
        assert!(!active(schedule(1320, 120), &ctx, 86_400 + 21 * 3600));
        assert!(!active(schedule(60, 1440), &ctx, 0));
    }

    #[test]
    fn until_expires_at_deadline() {
        let ctx = DeviceContext::default();
        assert!(active(Trigger::Until { unix_secs: 10 }, &ctx, 9));
        assert!(!active(Trigger::Until { unix_secs: 10 }, &ctx, 10));
    }

    #[test]
    fn budget_uses_local_day_and_monthly_reset() {
        let ctx = DeviceContext {
            utc_offset_minutes: 60,
            ..DeviceContext::default()
        };
        let mut ledger = DailyLedger::default();
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2024, 3, 1), 19_783);
        let today = days_from_civil(2024, 1, 1) as i32;
        let dec28 = days_from_civil(2023, 12, 28) as i32;
        let now = midnight(today, offset(&ctx)) as u64;
        ledger.add(today, "app", 2, 3);
        ledger.add(dec28, "app", 4, 1);
        ledger.add(dec28 - 1, "app", 100, 100);
        ledger.add(today, "other", 100, 100);
        let budget =
            |period, bytes| is_active(&rule(Trigger::Budget { period, bytes }), &ctx, now, &ledger);
        assert!(budget(BudgetPeriod::Daily, 5));
        assert!(!budget(BudgetPeriod::Daily, 6));
        let monthly = BudgetPeriod::Monthly { reset_day: 28 };
        assert_eq!(period_start(monthly, today), Some(dec28));
        assert_eq!(period_start(monthly, today + 27), Some(today + 27));
        assert!(budget(monthly, 10));
        assert!(!budget(monthly, 11));
        assert!(!budget(BudgetPeriod::Monthly { reset_day: 29 }, 1));
    }

    #[test]
    fn mutations_context_and_expiry_update_the_overlay_and_store() {
        let dir = std::env::temp_dir().join(format!("nw-conditions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let engine = Engine::with_config_dir(
            Box::new(netcore::NullBackend {
                reason: "test".into(),
            }),
            false,
            dir.clone(),
        );
        let core = NetCore::with_engine(engine);
        let key = String::from("app");
        let id = core.add_cond_rule(key.clone(), CondAction::Block, Trigger::ScreenOff);
        assert!(core.lock().rules.blocker_on);
        assert_eq!(core.rules()[0].cond_rules, 1);
        assert_eq!(CondStore::load(&dir).unwrap().rules[0].id, id);
        assert!(core.active_cond_rule_ids().is_empty());
        core.set_context(DeviceContext {
            screen_on: false,
            utc_offset_minutes: -180,
            ..DeviceContext::default()
        });
        assert_eq!(core.lock().utc_offset_secs, -10_800);
        assert!(core.lock().overlay.get(&key).unwrap().deny_out);
        assert_eq!(core.active_cond_rule_ids(), [id]);
        let add_limit = |down, up| {
            core.add_cond_rule(
                key.clone(),
                CondAction::Limit { down, up },
                Trigger::ScreenOff,
            )
        };
        let limit_a = add_limit(Some(100), None);
        let limit_b = add_limit(Some(70), Some(90));
        {
            let engine = core.lock();
            let app = engine.overlay.get(&key).unwrap();
            assert_eq!((app.limit_in, app.limit_out), (Some(70), Some(90)));
        }
        core.remove_cond_rule(limit_a);
        core.remove_cond_rule(limit_b);
        let budget = core.add_cond_rule(
            key.clone(),
            CondAction::Block,
            Trigger::Budget {
                period: BudgetPeriod::Daily,
                bytes: 4,
            },
        );
        {
            let mut engine = core.lock();
            engine
                .ledger
                .add(local_day(signed_unix(now_unix()), -10_800), &key, 3, 1);
            core.reevaluate(&mut engine);
        }
        let status = &core.budget_status()[0];
        let daily = core.daily_usage(Some(key.clone()), 1);
        assert_eq!((status.rule_id, status.used, status.limit), (budget, 4, 4));
        assert_eq!(
            (daily[0].down, daily[0].up, daily[0].day_start_unix),
            (3, 1, status.period_start_unix)
        );
        assert!(core.active_cond_rule_ids().contains(&budget));
        core.remove_cond_rule(budget);
        core.set_cond_rule_enabled(id, false);
        assert!(core.lock().overlay.apps.is_empty());
        assert!(core.active_cond_rule_ids().is_empty());
        core.set_cond_rule_enabled(id, true);
        assert_eq!(core.active_cond_rule_ids(), [id]);
        core.add_cond_rule(
            key.clone(),
            CondAction::Block,
            Trigger::Until { unix_secs: 0 },
        );
        assert_eq!(CondStore::load(&dir).unwrap().rules.len(), 1);
        core.remove_cond_rule(id);
        assert!(core.cond_rules(Some(key.clone())).is_empty());
        core.add_cond_rule(key.clone(), CondAction::Block, Trigger::ScreenOff);
        core.clear_rules(key);
        assert!(core.lock().overlay.apps.is_empty());
        assert!(core.rules().is_empty());
        assert!(CondStore::load(&dir).unwrap().rules.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
