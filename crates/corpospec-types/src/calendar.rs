//! Shared civil dates for operational intervals. No clock, timezone or
//! holiday assumptions. Financial day-count conventions are independent.
use crate::common::IsoDate;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Day {
    year: i64,
    month: i64,
    day: i64,
}

fn last_day(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    }
}

impl Day {
    fn parse(s: &str) -> Option<Self> {
        if s.len() != 10
            || !s.bytes().enumerate().all(|(i, b)| match i {
                4 | 7 => b == b'-',
                _ => b.is_ascii_digit(),
            })
        {
            return None;
        }
        let year = s[..4].parse().ok()?;
        let month = s[5..7].parse().ok()?;
        let day = s[8..].parse().ok()?;
        (year != 0 && (1..=last_day(year, month)).contains(&day)).then_some(Self {
            year,
            month,
            day,
        })
    }

    /// Keep the start day if possible, otherwise use the final day of the
    /// target month. A computed anniversary beyond 9999 sorts after all inputs.
    fn anniversary(self, months: u8) -> Self {
        let offset = self.month - 1 + i64::from(months);
        let year = self.year + offset / 12;
        let month = 1 + offset % 12;
        Self {
            year,
            month,
            day: self.day.min(last_day(year, month)),
        }
    }
}

/// Proleptic Gregorian days since 1970-01-01. Howard Hinnant's days from
/// civil algorithm with a March year start. The validated year is 1..=9999.
pub(crate) fn days_from_iso_date(s: &str) -> Option<i64> {
    let Day { year, month, day } = Day::parse(s)?;
    let y = if month <= 2 { year - 1 } else { year };
    let era = y / 400;
    let yoe = y - era * 400;
    let march_month = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * march_month + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146097 + doe - 719468)
}

pub(crate) fn days_between(from: &IsoDate, to: &IsoDate) -> Option<i64> {
    Some(days_from_iso_date(&to.0)? - days_from_iso_date(&from.0)?)
}

/// A forward interval includes today, excludes prior dates and never adds
/// an untrusted window size to a date.
pub(crate) fn within_days(from: &IsoDate, to: &IsoDate, days: i64) -> bool {
    days_between(from, to).is_some_and(|gap| (0..=days).contains(&gap))
}

pub(crate) fn contains(start: &IsoDate, end: Option<&IsoDate>, date: &IsoDate) -> bool {
    days_between(start, date).is_some_and(|n| n >= 0)
        && end.is_none_or(|e| days_between(date, e).is_some_and(|n| n >= 0))
}

pub(crate) fn has_elapsed(start: &IsoDate, date: &IsoDate, months: u8) -> bool {
    Day::parse(&start.0)
        .zip(Day::parse(&date.0))
        .is_some_and(|(a, b)| a.anniversary(months) <= b)
}

pub(crate) fn within_last_year(test: &IsoDate, today: &IsoDate) -> bool {
    Day::parse(&test.0)
        .zip(Day::parse(&today.0))
        .is_some_and(|(a, b)| a <= b && b <= a.anniversary(12))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_noncanonical_or_impossible_days() {
        for s in [
            "0000-01-01",
            "2024-2-29",
            "2024-02-1",
            "2024-00-01",
            "2024-01-00",
            "2024-04-31",
            "1900-02-29",
            "2100-02-29",
            "2023-02-29",
            "2024-02-29Z",
            "2024-02-29\n",
            "2024/01/01",
            "2024-+1-01",
            "2024-01-ß",
            "99999999999999999-01-01",
        ] {
            assert_eq!(days_from_iso_date(s), None, "{s}");
        }
    }

    #[test]
    fn spans_cover_leap_centuries_and_supported_extremes() {
        let a = IsoDate("0001-01-01".into());
        let b = IsoDate("9999-12-31".into());
        assert_eq!(days_between(&a, &b), Some(3_652_058));
        assert_eq!(days_between(&b, &a), Some(-3_652_058));
        assert!(within_days(&a, &b, i64::MAX));
        assert!(!within_days(&a, &a, i64::MIN));
        assert!(!within_days(&b, &a, i64::MAX));
        assert!(within_last_year(&b, &b));
        assert!(!has_elapsed(&b, &b, 6));
        for (start, end, days) in [
            ("1900-02-28", "1900-03-01", 1),
            ("2000-02-28", "2000-03-01", 2),
            ("2100-02-28", "2100-03-01", 1),
            ("2026-12-31", "2027-01-01", 1),
            ("2023-03-01", "2024-03-01", 366),
        ] {
            assert_eq!(
                days_between(&IsoDate(start.into()), &IsoDate(end.into())),
                Some(days)
            );
        }
    }
}
