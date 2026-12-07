//! Which changes are noise. Pure.
//!
//! Some facts move every day without anything happening: an age in days grows by the time
//! that passed, and a temperature or free memory is one sample taken at whatever moment
//! the check ran. Reporting those buries the lines that matter.

use domovoi_core::DigestFact;
use jiff::SignedDuration;

/// A temperature has to rise at least this much to be worth a line; a fall never is.
pub const TEMPERATURE_RISE_C: f64 = 10.0;
/// Free memory has to move at least this fraction of its previous value to be a change.
pub const MEMORY_TOLERANCE: f64 = 0.25;

const SECS_PER_DAY: f64 = 86_400.0;
/// How far an age may drift from the clock and still count as ticking, in days.
const CLOCK_SLACK_DAYS: f64 = 0.05;

/// How one numeric fact moved since the reading it is compared with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Move {
    /// Nothing worth a line: inside the tolerance, or only the clock advancing.
    Still,
    /// An age that went back, so whatever it counts restarted (a new image, a reboot).
    Reset,
    /// A real change.
    Changed,
}

/// Whether the fact counts time in days, so it grows by the time that passed.
#[must_use]
pub fn is_clock(fact: &DigestFact) -> bool {
    matches!(fact.unit.as_deref(), Some("days" | "d"))
}

fn is_temperature(fact: &DigestFact) -> bool {
    fact.unit.as_deref() == Some("°C")
}

fn is_memory(fact: &DigestFact) -> bool {
    fact.key.starts_with("memory.")
}

fn moved(now: f64, before: f64, tolerance: f64) -> bool {
    (now - before).abs() > tolerance * before.abs().max(f64::EPSILON)
}

/// How `fact` moved from `from` to `value` over `period`; `tolerance` is the default
/// fraction below which a change is not one.
#[must_use]
pub fn classify(
    fact: &DigestFact,
    value: f64,
    from: f64,
    period: SignedDuration,
    tolerance: f64,
) -> Move {
    let delta = value - from;
    if is_clock(fact) {
        let elapsed = period.as_secs_f64() / SECS_PER_DAY;
        let slack = CLOCK_SLACK_DAYS.max(elapsed * tolerance);
        // Counting up (an age) or down (days left), at the speed of the clock.
        if (delta.abs() - elapsed).abs() <= slack {
            return Move::Still;
        }
        if delta < 0.0 && value < from {
            return Move::Reset;
        }
        return Move::Changed;
    }
    let real = if is_temperature(fact) {
        delta >= TEMPERATURE_RISE_C
    } else if is_memory(fact) {
        moved(value, from, MEMORY_TOLERANCE)
    } else {
        moved(value, from, tolerance)
    };
    if real { Move::Changed } else { Move::Still }
}

#[cfg(test)]
mod tests {
    use domovoi_core::{FactValue, HostId};
    use jiff::Timestamp;
    use uuid::Uuid;

    use super::*;

    fn fact(key: &str, unit: &str) -> DigestFact {
        DigestFact {
            host: HostId::from_uuid(Uuid::from_u128(1)),
            key: key.to_owned(),
            label: key.to_owned(),
            value: FactValue::Number(0.0),
            unit: Some(unit.to_owned()),
            observed_at: Timestamp::UNIX_EPOCH,
        }
    }

    const H16: SignedDuration = SignedDuration::from_hours(16);

    #[test]
    fn an_age_growing_with_the_clock_is_not_a_change() {
        let age = fact("container.sonarr.image_age_days", "days");
        assert_eq!(classify(&age, 9.1, 8.4333, H16, 0.01), Move::Still);
        let uptime = fact("system.uptime_days", "d");
        assert_eq!(classify(&uptime, 16.7, 16.0333, H16, 0.01), Move::Still);
    }

    #[test]
    fn days_left_falling_with_the_clock_is_not_a_change() {
        let left = fact("tls.example.days_left", "days");
        assert_eq!(classify(&left, 29.3, 29.9667, H16, 0.01), Move::Still);
    }

    #[test]
    fn an_age_that_went_back_is_a_reset() {
        let age = fact("container.llama.image_age_days", "days");
        assert_eq!(classify(&age, 1.0, 1.4, H16, 0.01), Move::Reset);
    }

    #[test]
    fn days_left_jumping_up_is_a_change() {
        let left = fact("tls.example.days_left", "days");
        assert_eq!(classify(&left, 89.0, 29.0, H16, 0.01), Move::Changed);
    }

    #[test]
    fn a_falling_or_small_temperature_swing_is_not_a_change() {
        let cpu = fact("temperature.cpu.max_c", "°C");
        assert_eq!(classify(&cpu, 42.8, 52.8, H16, 0.01), Move::Still);
        assert_eq!(classify(&cpu, 55.0, 49.0, H16, 0.01), Move::Still);
        assert_eq!(classify(&cpu, 70.0, 50.0, H16, 0.01), Move::Changed);
    }

    #[test]
    fn free_memory_needs_a_quarter_to_move() {
        let mem = fact("memory.available_gib", "GiB");
        assert_eq!(classify(&mem, 14.0, 15.0, H16, 0.01), Move::Still);
        assert_eq!(classify(&mem, 6.0, 15.0, H16, 0.01), Move::Changed);
    }

    #[test]
    fn other_facts_keep_the_default_tolerance() {
        let disk = fact("disk./mnt/data1.free_gib", "GiB");
        assert_eq!(classify(&disk, 667.0, 685.5, H16, 0.01), Move::Changed);
        assert_eq!(classify(&disk, 685.0, 685.5, H16, 0.01), Move::Still);
    }
}
