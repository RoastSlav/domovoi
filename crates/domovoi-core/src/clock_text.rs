//! Times written into text a person reads: chat replies, cards and step reasons.
//!
//! Stored times stay UTC. Text names the time in the hub's configured zone with the zone's
//! label (`17:42 EET`, `15:42 UTC`), so a reader in that zone sees their own clock and any
//! other reader can tell which clock it is.

use jiff::Timestamp;
use jiff::tz::TimeZone;

/// `at` as `HH:MM` and the zone's label, in `zone`.
#[must_use]
pub fn clock_in(at: Timestamp, zone: &TimeZone) -> String {
    at.to_zoned_datetime(zone.clone())
        .strftime("%H:%M %Z")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_time_and_label_in_the_zone() {
        let at: Timestamp = "2026-12-04T15:42:00Z".parse().unwrap();
        assert_eq!(clock_in(at, &TimeZone::UTC), "15:42 UTC");
        let sofia = TimeZone::get("Europe/Sofia").unwrap();
        assert_eq!(clock_in(at, &sofia), "17:42 EET");
    }
}
