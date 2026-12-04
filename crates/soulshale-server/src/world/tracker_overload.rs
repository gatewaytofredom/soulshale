//! Overload protection of the entity tracker: the movement update intervals follow the
//! smoothed world tick time.

use std::time::Duration;

use soulshale_config::TrackingRules;

/// Overload protection of the entity tracker (`performance.entity-tracking.overload-*`):
/// scales the movement update intervals with the smoothed world tick time.
#[derive(Debug)]
pub(super) struct Overload {
    /// Smoothed world tick time in milliseconds.
    pub(super) average_millis: f64,
    /// The factor on the update intervals (1 = Vanilla).
    pub(super) scale: i32,
    /// Ticks since the scale last changed.
    since_change: u32,
}

impl Default for Overload {
    fn default() -> Overload {
        Overload {
            average_millis: 0.0,
            scale: 1,
            since_change: 0,
        }
    }
}

impl Overload {
    /// Ticks between two steps of the scale.
    const STEP_TICKS: u32 = 20;

    pub(super) fn update(&mut self, elapsed: Duration, rules: &TrackingRules, world: &str) {
        let millis = elapsed.as_secs_f64() * 1000.0;
        self.average_millis = self.average_millis * 0.9 + millis * 0.1;
        self.since_change = self.since_change.saturating_add(1);
        let Some(target) = rules.overload_tick_millis.get() else {
            self.scale = 1;
            return;
        };
        let max = i32::try_from(rules.overload_max_interval_scale)
            .unwrap_or(1)
            .max(1);
        let target = f64::from(target);
        let scale = if self.average_millis > target && self.scale < max {
            self.scale + 1
        } else if self.average_millis < target * 0.6 && self.scale > 1 {
            self.scale - 1
        } else {
            self.scale.min(max)
        };
        if scale != self.scale && self.since_change >= Self::STEP_TICKS {
            if scale > self.scale {
                log::warn!(
                    "{world} is overloaded ({:.1} ms per tick): entity movement updates are sent \
                     every {scale}x their interval",
                    self.average_millis
                );
            } else {
                log::info!("{world}: entity movement updates every {scale}x their interval");
            }
            self.scale = scale;
            self.since_change = 0;
        }
    }
}
