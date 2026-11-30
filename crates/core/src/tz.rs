//! Timezone resolution for learning dates, streaks, forecast, and bury.
//! Prefer this over fixed-offset-only parsing.

use chrono::{DateTime, Duration, FixedOffset, NaiveDate, NaiveTime, TimeZone, Timelike, Utc};
use chrono_tz::Tz;

/// Resolved zone: fixed offset or named IANA (chrono-tz).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Fixed(FixedOffset),
    Named(Tz),
}

/// Result of [`resolve`]: zone plus label for API / settings echo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTz {
    pub zone: Zone,
    /// Kept as stored for valid input. Always `"UTC"` on fallback.
    pub label: String,
}

/// Resolve `UTC` / `Z` / `±HH:MM` / IANA name. Invalid → UTC with label `"UTC"`.
pub fn resolve(input: &str) -> ResolvedTz {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return utc_fallback();
    }
    if trimmed.eq_ignore_ascii_case("utc") || trimmed == "Z" {
        return ResolvedTz {
            zone: Zone::Fixed(FixedOffset::east_opt(0).expect("zero offset")),
            label: trimmed.to_owned(),
        };
    }
    if let Some(offset) = parse_fixed_offset(trimmed) {
        return ResolvedTz {
            zone: Zone::Fixed(offset),
            label: trimmed.to_owned(),
        };
    }
    if let Ok(tz) = trimmed.parse::<Tz>() {
        return ResolvedTz {
            zone: Zone::Named(tz),
            label: trimmed.to_owned(),
        };
    }
    utc_fallback()
}

fn utc_fallback() -> ResolvedTz {
    ResolvedTz {
        zone: Zone::Fixed(FixedOffset::east_opt(0).expect("zero offset")),
        label: "UTC".to_owned(),
    }
}

fn parse_fixed_offset(timezone: &str) -> Option<FixedOffset> {
    if !timezone.starts_with('+') && !timezone.starts_with('-') {
        return None;
    }
    let sign = if timezone.starts_with('-') { -1i32 } else { 1i32 };
    let body = &timezone[1..];
    let parts: Vec<&str> = body.split(':').collect();
    if parts.is_empty() {
        return None;
    }
    let hours: i32 = parts[0].parse().ok()?;
    let mins: i32 = if parts.len() > 1 {
        parts[1].parse().ok()?
    } else {
        0
    };
    let secs = sign * (hours * 3600 + mins * 60);
    FixedOffset::east_opt(secs)
}

impl Zone {
    pub fn local_date(self, now: DateTime<Utc>) -> NaiveDate {
        match self {
            Self::Fixed(offset) => now.with_timezone(&offset).date_naive(),
            Self::Named(tz) => now.with_timezone(&tz).date_naive(),
        }
    }

    pub fn local_hour(self, now: DateTime<Utc>) -> u32 {
        match self {
            Self::Fixed(offset) => now.with_timezone(&offset).hour(),
            Self::Named(tz) => now.with_timezone(&tz).hour(),
        }
    }

    /// Start of `date` in this zone, as UTC. DST-aware for named zones.
    pub fn day_start_utc(self, date: NaiveDate) -> DateTime<Utc> {
        let naive = date.and_time(NaiveTime::from_hms_opt(0, 0, 0).expect("midnight"));
        local_to_utc(self, naive)
    }

    /// Next calendar midnight after `now` in this zone, as UTC.
    pub fn next_local_midnight(self, now: DateTime<Utc>) -> DateTime<Utc> {
        let today = self.local_date(now);
        let tomorrow = today.succ_opt().unwrap_or(today);
        self.day_start_utc(tomorrow)
    }
}

fn local_to_utc(zone: Zone, naive: chrono::NaiveDateTime) -> DateTime<Utc> {
    match zone {
        Zone::Fixed(offset) => map_local(offset.from_local_datetime(&naive), naive),
        Zone::Named(tz) => map_local(tz.from_local_datetime(&naive), naive),
    }
}

fn map_local<Tz: TimeZone>(
    mapped: chrono::LocalResult<DateTime<Tz>>,
    naive: chrono::NaiveDateTime,
) -> DateTime<Utc> {
    match mapped {
        chrono::LocalResult::Single(dt) => dt.with_timezone(&Utc),
        chrono::LocalResult::Ambiguous(earliest, _) => earliest.with_timezone(&Utc),
        chrono::LocalResult::None => {
            // Rare gap at midnight; nudge forward one hour then fall back to treating naive as UTC.
            let nudged = naive + Duration::hours(1);
            DateTime::<Utc>::from_naive_utc_and_offset(nudged, Utc)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Clock, FakeClock};

    fn utc(iso: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(iso)
            .unwrap()
            .with_timezone(&Utc)
    }

    #[test]
    fn nairobi_streak_rollover_at_21z() {
        // Africa/Nairobi is UTC+3 year-round. 21:00Z == local midnight.
        let before = FakeClock::new(utc("2026-06-05T20:59:59Z"));
        let after = FakeClock::new(utc("2026-06-05T21:00:00Z"));
        let zone = resolve("Africa/Nairobi").zone;
        assert_eq!(
            zone.local_date(before.now_utc()),
            NaiveDate::from_ymd_opt(2026, 6, 5).unwrap()
        );
        assert_eq!(
            zone.local_date(after.now_utc()),
            NaiveDate::from_ymd_opt(2026, 6, 6).unwrap()
        );
        assert_eq!(resolve("Africa/Nairobi").label, "Africa/Nairobi");
    }

    #[test]
    fn america_new_york_across_dst_spring_forward() {
        // 2026-03-08: US clocks spring forward 02:00 → 03:00 local (EST→EDT).
        let zone = resolve("America/New_York").zone;
        let before = FakeClock::new(utc("2026-03-08T06:30:00Z")); // 01:30 EST
        let after = FakeClock::new(utc("2026-03-08T07:30:00Z")); // 03:30 EDT
        assert_eq!(
            zone.local_date(before.now_utc()),
            NaiveDate::from_ymd_opt(2026, 3, 8).unwrap()
        );
        assert_eq!(zone.local_hour(before.now_utc()), 1);
        assert_eq!(
            zone.local_date(after.now_utc()),
            NaiveDate::from_ymd_opt(2026, 3, 8).unwrap()
        );
        assert_eq!(zone.local_hour(after.now_utc()), 3);

        // Local midnights: EST (UTC-5) before, EDT (UTC-4) after.
        let mar8 = NaiveDate::from_ymd_opt(2026, 3, 8).unwrap();
        let mar9 = NaiveDate::from_ymd_opt(2026, 3, 9).unwrap();
        assert_eq!(zone.day_start_utc(mar8), utc("2026-03-08T05:00:00Z"));
        assert_eq!(zone.day_start_utc(mar9), utc("2026-03-09T04:00:00Z"));
    }

    #[test]
    fn invalid_zone_falls_back_to_utc_label() {
        let resolved = resolve("Not/AZone");
        assert_eq!(resolved.label, "UTC");
        assert_eq!(
            resolved.zone.local_date(utc("2026-06-05T22:00:00Z")),
            NaiveDate::from_ymd_opt(2026, 6, 5).unwrap()
        );
        assert_eq!(resolve("").label, "UTC");
        assert_eq!(resolve("Etc/Garbage").label, "UTC");
    }

    #[test]
    fn buried_until_next_local_midnight() {
        let zone = resolve("Africa/Nairobi").zone;
        let clock = FakeClock::new(utc("2026-11-21T12:00:00Z"));
        // Next Nairobi midnight = 2026-11-22 00:00 +03 = 2026-11-21 21:00Z
        assert_eq!(
            zone.next_local_midnight(clock.now_utc()),
            utc("2026-11-21T21:00:00Z")
        );

        let utc_zone = resolve("UTC").zone;
        let clock_utc = FakeClock::new(utc("2026-11-21T12:00:00Z"));
        assert_eq!(
            utc_zone.next_local_midnight(clock_utc.now_utc()),
            utc("2026-11-22T00:00:00Z")
        );
    }

    #[test]
    fn fixed_offsets_still_work() {
        let clock = FakeClock::new(utc("2026-06-05T22:30:00Z"));
        assert_eq!(
            resolve("+03:00").zone.local_date(clock.now_utc()),
            NaiveDate::from_ymd_opt(2026, 6, 6).unwrap()
        );
        assert_eq!(resolve("Z").label, "Z");
        assert_eq!(resolve("UTC").label, "UTC");
    }
}
