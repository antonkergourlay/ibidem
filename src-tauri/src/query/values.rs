//! Interpretation of the values of `before:`/`after:`, `older_than:`/`newer_than:`,
//! `larger:`/`smaller:`. Every function returns `None` on an invalid value (never panics,
//! checked arithmetic).

use chrono::{LocalResult, NaiveDate, TimeZone};

use super::DateZone;

const DAY_SECS: i64 = 86_400;
/// Step of the search for the first valid instant of a day whose midnight does not exist (DST).
const GAP_STEP_MINUTES: i64 = 15;

/// Start (Unix seconds, UTC) of the period designated by `s`, at midnight **local time** in
/// `zone` (with `DateZone::Local`, the offset is the one in effect on that date).
///
/// Formats: `YYYY/MM/DD`, `YYYY-MM-DD`, `DD/MM/YYYY`, `DD-MM-YYYY` (French convention),
/// `YYYY/MM`, `YYYY-MM` (1st of the month), `YYYY` (January 1st). Day and month on 1 or 2
/// digits, year on 4 digits, a single kind of separator.
pub(super) fn parse_date_start(s: &str, zone: DateZone) -> Option<i64> {
    let date = parse_calendar_date(s)?;
    match zone {
        DateZone::Fixed(offset_secs) => date
            .and_hms_opt(0, 0, 0)?
            .and_utc()
            .timestamp()
            .checked_sub(i64::from(offset_secs)),
        DateZone::Local => midnight_in(&chrono::Local, date),
    }
}

/// First instant (Unix seconds, UTC) of the day `date` in the time zone `tz`: local midnight,
/// the earlier of the two if it is ambiguous, or the end of the clock jump if it does not exist.
pub(super) fn midnight_in<Tz: TimeZone>(tz: &Tz, date: NaiveDate) -> Option<i64> {
    let midnight = date.and_hms_opt(0, 0, 0)?;
    let steps = DAY_SECS / 60 / GAP_STEP_MINUTES;
    (0..steps).find_map(|step| {
        let local =
            midnight.checked_add_signed(chrono::Duration::minutes(step * GAP_STEP_MINUTES))?;
        match tz.from_local_datetime(&local) {
            LocalResult::Single(t) => Some(t.timestamp()),
            LocalResult::Ambiguous(a, b) => Some(a.timestamp().min(b.timestamp())),
            LocalResult::None => None,
        }
    })
}

/// Calendar date designated by `s` (see [`parse_date_start`] for the formats).
fn parse_calendar_date(s: &str) -> Option<NaiveDate> {
    let s = s.trim();
    let sep = if s.contains('/') { '/' } else { '-' };
    if s.contains('/') && s.contains('-') {
        return None;
    }
    let parts: Vec<&str> = s.split(sep).collect();
    if parts
        .iter()
        .any(|p| p.is_empty() || p.len() > 4 || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let short = |p: &str| p.len() <= 2;
    let num = |p: &str| p.parse::<u32>().ok();
    let (year, month, day) = match parts.as_slice() {
        [y] if y.len() == 4 => (num(y)?, 1, 1),
        [y, m] if y.len() == 4 && short(m) => (num(y)?, num(m)?, 1),
        [y, m, d] if y.len() == 4 && short(m) && short(d) => (num(y)?, num(m)?, num(d)?),
        [d, m, y] if y.len() == 4 && short(m) && short(d) => (num(y)?, num(m)?, num(d)?),
        _ => return None,
    };
    NaiveDate::from_ymd_opt(i32::try_from(year).ok()?, month, day)
}

/// Relative duration in seconds: `<n>d` (days), `<n>w` (weeks), `<n>m` (months **= 30 days**),
/// `<n>y` (years **= 365 days**), case-insensitive unit. Deliberate calendar approximation
/// (like Gmail): `older_than:1m` = more than 30 × 24 h before now.
pub(super) fn parse_relative_secs(s: &str) -> Option<i64> {
    let s = s.trim();
    let unit = s.chars().last()?;
    let unit_secs = match unit.to_ascii_lowercase() {
        'd' => DAY_SECS,
        'w' => 7 * DAY_SECS,
        'm' => 30 * DAY_SECS,
        'y' => 365 * DAY_SECS,
        _ => return None,
    };
    // The unit is ASCII: removing its byte is safe.
    let digits = &s[..s.len() - 1];
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<i64>().ok()?.checked_mul(unit_secs)
}

/// Size in bytes: `12345`, `500K`, `10M`, `1G` (powers of 1024), case-insensitive, optional
/// `b`/`o` suffix (`10MB`, `10Mo`, `12345b`).
pub(super) fn parse_size(s: &str) -> Option<u64> {
    let lower = s.trim().to_ascii_lowercase();
    let s = lower.strip_suffix(['b', 'o']).unwrap_or(&lower);
    let (digits, multiplier) = match s.chars().last()? {
        'k' => (&s[..s.len() - 1], 1024u64),
        'm' => (&s[..s.len() - 1], 1024 * 1024),
        'g' => (&s[..s.len() - 1], 1024 * 1024 * 1024),
        _ => (s, 1),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u64>().ok()?.checked_mul(multiplier)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed(s: &str, offset: i32) -> Option<i64> {
        parse_date_start(s, DateZone::Fixed(offset))
    }

    #[test]
    fn dates() {
        assert_eq!(fixed("2024/01/01", 0), Some(1_704_067_200));
        assert_eq!(fixed("01/01/2024", 3600), Some(1_704_067_200 - 3600));
        assert_eq!(fixed("2024", 0), Some(1_704_067_200));
        assert_eq!(fixed("2024/1", 0), Some(1_704_067_200));
        assert_eq!(fixed("2024/01-01", 0), None);
        assert_eq!(fixed("2024//01", 0), None);
        assert_eq!(fixed("2024/001/01", 0), None);
        assert!(fixed("2024/02/29", 0).is_some());
        assert_eq!(fixed("2023/02/29", 0), None);
        assert_eq!(fixed("", 0), None);
        assert_eq!(fixed("１２３４", 0), None);
        assert!(fixed("0000", i32::MAX).is_some());
        assert!(parse_date_start("2024/07/01", DateZone::Local).is_some());
        assert_eq!(parse_date_start("2024/13/01", DateZone::Local), None);
    }

    /// Fake "Paris 2024" time zone: UTC+1, UTC+2 from 31/03 01:00 UTC to 27/10 01:00 UTC.
    /// `midnight_gap` variant: the switch to summer time happens at local midnight (00:00 → 01:00).
    #[derive(Debug, Clone, Copy)]
    struct FakeParis {
        midnight_gap: bool,
    }

    impl FakeParis {
        fn summer_utc(&self) -> (chrono::NaiveDateTime, chrono::NaiveDateTime) {
            let start = if self.midnight_gap {
                // 2024-03-31 00:00 winter time = 2024-03-30 23:00 UTC.
                NaiveDate::from_ymd_opt(2024, 3, 30).and_then(|d| d.and_hms_opt(23, 0, 0))
            } else {
                NaiveDate::from_ymd_opt(2024, 3, 31).and_then(|d| d.and_hms_opt(1, 0, 0))
            };
            let end = NaiveDate::from_ymd_opt(2024, 10, 27).and_then(|d| d.and_hms_opt(1, 0, 0));
            (start.expect("start"), end.expect("end"))
        }
        fn offset_at_utc(&self, utc: &chrono::NaiveDateTime) -> chrono::FixedOffset {
            let (start, end) = self.summer_utc();
            let secs = if *utc >= start && *utc < end {
                7200
            } else {
                3600
            };
            chrono::FixedOffset::east_opt(secs).expect("offset")
        }
    }

    impl TimeZone for FakeParis {
        type Offset = chrono::FixedOffset;
        fn from_offset(_: &chrono::FixedOffset) -> Self {
            FakeParis {
                midnight_gap: false,
            }
        }
        fn offset_from_local_date(&self, local: &NaiveDate) -> LocalResult<chrono::FixedOffset> {
            self.offset_from_local_datetime(&local.and_hms_opt(0, 0, 0).expect("midnight"))
        }
        fn offset_from_local_datetime(
            &self,
            local: &chrono::NaiveDateTime,
        ) -> LocalResult<chrono::FixedOffset> {
            let candidates: Vec<chrono::FixedOffset> = [3600, 7200]
                .into_iter()
                .filter_map(|secs| {
                    let utc = *local - chrono::Duration::seconds(secs);
                    let offset = self.offset_at_utc(&utc);
                    (offset.local_minus_utc() == secs as i32).then_some(offset)
                })
                .collect();
            match candidates.as_slice() {
                [] => LocalResult::None,
                [one] => LocalResult::Single(*one),
                [a, b, ..] => LocalResult::Ambiguous(*a, *b),
            }
        }
        fn offset_from_utc_date(&self, utc: &NaiveDate) -> chrono::FixedOffset {
            self.offset_at_utc(&utc.and_hms_opt(0, 0, 0).expect("midnight"))
        }
        fn offset_from_utc_datetime(&self, utc: &chrono::NaiveDateTime) -> chrono::FixedOffset {
            self.offset_at_utc(utc)
        }
    }

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("date")
    }

    fn utc_ts(y: i32, m: u32, d: u32, h: u32) -> i64 {
        day(y, m, d)
            .and_hms_opt(h, 0, 0)
            .expect("hour")
            .and_utc()
            .timestamp()
    }

    #[test]
    fn midnight_uses_the_offset_in_force_on_that_date() {
        let paris = FakeParis {
            midnight_gap: false,
        };
        // Winter: midnight = 23:00 UTC the day before; summer: 22:00 UTC the day before.
        assert_eq!(
            midnight_in(&paris, day(2024, 1, 15)),
            Some(utc_ts(2024, 1, 14, 23))
        );
        assert_eq!(
            midnight_in(&paris, day(2024, 7, 1)),
            Some(utc_ts(2024, 6, 30, 22))
        );
        // Clock change days (at 02:00/03:00 local): midnight keeps the previous offset.
        assert_eq!(
            midnight_in(&paris, day(2024, 3, 31)),
            Some(utc_ts(2024, 3, 30, 23))
        );
        assert_eq!(
            midnight_in(&paris, day(2024, 10, 27)),
            Some(utc_ts(2024, 10, 26, 22))
        );
    }

    #[test]
    fn nonexistent_midnight_starts_at_end_of_gap() {
        let paris = FakeParis { midnight_gap: true };
        // 00:00 does not exist: the day starts at 01:00 summer time = 23:00 UTC the day before.
        assert_eq!(
            midnight_in(&paris, day(2024, 3, 31)),
            Some(utc_ts(2024, 3, 30, 23))
        );
    }

    #[test]
    fn relative() {
        assert_eq!(parse_relative_secs("3d"), Some(3 * DAY_SECS));
        assert_eq!(parse_relative_secs("2W"), Some(14 * DAY_SECS));
        assert_eq!(parse_relative_secs("1m"), Some(30 * DAY_SECS));
        assert_eq!(parse_relative_secs("1y"), Some(365 * DAY_SECS));
        assert_eq!(parse_relative_secs("d"), None);
        assert_eq!(parse_relative_secs("3"), None);
        assert_eq!(parse_relative_secs("-3d"), None);
        assert_eq!(parse_relative_secs("3é"), None);
        assert_eq!(parse_relative_secs("é3d"), None);
        assert_eq!(parse_relative_secs("9223372036854775807y"), None);
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_size("12345"), Some(12_345));
        assert_eq!(parse_size("12345b"), Some(12_345));
        assert_eq!(parse_size("1kO"), Some(1024));
        assert_eq!(parse_size("b"), None);
        assert_eq!(parse_size("kb"), None);
        assert_eq!(parse_size("1.5M"), None);
        assert_eq!(parse_size("ék"), None);
        assert_eq!(parse_size("18446744073709551615G"), None);
    }
}
