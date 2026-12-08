// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0

use crate::SharedString;
use jiff::civil::Date;

fn checked_date(year: i32, month: u32, day: u32) -> Option<Date> {
    Date::new(i16::try_from(year).ok()?, i8::try_from(month).ok()?, i8::try_from(day).ok()?).ok()
}

fn date_parts(date: Date) -> [i32; 3] {
    [i32::from(date.day()), i32::from(date.month()), i32::from(date.year())]
}

pub fn use_24_hour_format() -> bool {
    true
}

pub fn month_day_count(month: u32, year: i32) -> Option<i32> {
    Some(i32::from(checked_date(year, month, 1)?.days_in_month()))
}

pub fn month_offset(month: u32, year: i32) -> i32 {
    checked_date(year, month, 1)
        .map_or(0, |date| i32::from(date.weekday().to_sunday_zero_offset()))
}

pub fn format_date(format: &str, day: u32, month: u32, year: i32) -> SharedString {
    checked_date(year, month, day)
        .and_then(|date| jiff::fmt::strtime::format(format, date).ok())
        .map_or_else(SharedString::default, |value| crate::format!("{}", value))
}

pub fn parse_date(date: &str, format: &str) -> Option<[i32; 3]> {
    Date::strptime(format, date).ok().map(date_parts)
}

#[cfg(feature = "std")]
fn date_in_zone(timestamp: jiff::Timestamp, zone: &jiff::tz::TimeZone) -> [i32; 3] {
    // Chrono's Unix implementation falls back to UTC when neither the
    // local timezone nor the IANA fallback can be loaded. Preserve a valid
    // calendar date instead of feeding the DatePicker an invalid month.
    if zone.is_unknown() {
        return date_parts(jiff::tz::TimeZone::UTC.to_datetime(timestamp).date());
    }
    date_parts(zone.to_datetime(timestamp).date())
}

#[cfg(feature = "std")]
pub fn date_now() -> [i32; 3] {
    // Keep the existing unavailable-date sentinel for an unrepresentable
    // clock. A missing timezone alone must not make the calendar invalid.
    let Ok(timestamp) = jiff::Timestamp::try_from(std::time::SystemTime::now()) else {
        return [-1, -1, -1];
    };
    let zone = jiff::tz::TimeZone::try_system().unwrap_or(jiff::tz::TimeZone::UTC);
    date_in_zone(timestamp, &zone)
}

#[cfg(not(feature = "std"))]
pub fn date_now() -> [i32; 3] {
    [-1, -1, -1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_month_lengths_and_invalid_dates() {
        for (month, year, expected) in [(2, 1900, 28), (2, 2000, 29), (2, 2024, 29), (2, 2100, 28), (12, 2026, 31)] {
            assert_eq!(month_day_count(month, year), Some(expected));
        }
        for month in [0, 13, u32::MAX] {
            assert_eq!(month_day_count(month, 2026), None);
        }
        for year in [i32::MIN, i32::MAX, 10_000, -10_000] {
            assert_eq!(month_day_count(12, year), None);
        }
        assert_eq!(month_day_count(12, 9999), Some(31));
        assert_eq!(month_offset(9, 2024), 0);
        assert_eq!(month_offset(7, 2024), 1);
    }

    #[cfg(feature = "std")]
    #[test]
    fn calendar_uses_local_date_at_utc_day_boundaries() {
        use jiff::{tz::TimeZone, Timestamp};

        let lisbon = TimeZone::get("Europe/Lisbon").expect("Lisbon timezone database");
        let new_york = TimeZone::get("America/New_York").expect("New York timezone database");
        let utc = TimeZone::UTC;
        let before_utc_midnight: Timestamp = "2024-07-01T23:30:00Z".parse().unwrap();
        let after_utc_midnight: Timestamp = "2024-07-02T00:30:00Z".parse().unwrap();
        let winter: Timestamp = "2024-01-01T23:30:00Z".parse().unwrap();

        assert_eq!(date_in_zone(before_utc_midnight, &utc), [1, 7, 2024]);
        assert_eq!(date_in_zone(before_utc_midnight, &lisbon), [2, 7, 2024]);
        assert_eq!(date_in_zone(after_utc_midnight, &utc), [2, 7, 2024]);
        assert_eq!(date_in_zone(after_utc_midnight, &new_york), [1, 7, 2024]);
        assert_eq!(date_in_zone(winter, &lisbon), [1, 1, 2024]);
    }

    #[cfg(feature = "std")]
    #[test]
    fn unknown_timezone_preserves_valid_utc_calendar_fallback() {
        let unknown = jiff::tz::TimeZone::unknown();
        let utc = jiff::tz::TimeZone::UTC;
        for timestamp in [
            jiff::Timestamp::UNIX_EPOCH,
            "2024-12-31T23:59:59Z".parse().unwrap(),
            "2025-01-01T00:00:00Z".parse().unwrap(),
        ] {
            let actual = date_in_zone(timestamp, &unknown);
            assert_eq!(actual, date_in_zone(timestamp, &utc));
            assert!(checked_date(actual[2], actual[1] as u32, actual[0] as u32).is_some());
        }
    }

    #[test]
    fn date_picker_formats_round_trip_and_invalid_input() {
        assert_eq!(format_date("%B %Y", 15, 7, 2024).as_str(), "July 2024");
        assert_eq!(format_date("%a, %b %d", 15, 7, 2024).as_str(), "Mon, Jul 15");
        for (fmt, expected) in [("%m/%d/%Y", "02/29/2024"), ("%d/%m/%Y", "29/02/2024"), ("%Y-%m-%d", "2024-02-29")] {
            assert_eq!(format_date(fmt, 29, 2, 2024).as_str(), expected);
            assert_eq!(parse_date(expected, fmt), Some([29, 2, 2024]));
        }
        assert_eq!(parse_date("2023-02-29", "%Y-%m-%d"), None);
        assert!(format_date("%Y-%m-%d", 30, 2, 2024).is_empty());
        assert!(format_date("%", 1, 1, 2024).is_empty());
    }
}

#[cfg(feature = "ffi")]
mod ffi {
    #![allow(unsafe_code)]

    use super::*;

    #[unsafe(no_mangle)]
    pub extern "C" fn slint_date_time_date_now(d: &mut i32, m: &mut i32, y: &mut i32) {
        [*d, *m, *y] = date_now();
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn slint_date_time_parse_date(
        date: &SharedString,
        format: &SharedString,
        d: &mut i32,
        m: &mut i32,
        y: &mut i32,
    ) -> bool {
        if let Some(x) = parse_date(date, format) {
            [*d, *m, *y] = x;
            true
        } else {
            false
        }
    }
}
