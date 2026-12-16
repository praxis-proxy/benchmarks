//! Top-level benchmark report for serialization.
//!
//! `BenchmarkReport` wraps all scenario results.

use std::{
    collections::BTreeMap,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::{
    result::{ComparativeResults, ScenarioResults},
    scenario::ScenarioSettings,
};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Number of days in a full Gregorian leap-year cycle.
const DAYS_PER_CYCLE: i128 = 146_097;

/// Nanoseconds per second in a Unix timestamp.
const NANOS_PER_SECOND: i128 = 1_000_000_000;

// -----------------------------------------------------------------------------
// BenchmarkReport
// -----------------------------------------------------------------------------

/// Top-level benchmark report combining all results.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkReport {
    /// ISO 8601 timestamp of the report.
    pub timestamp: String,

    /// Git commit SHA.
    pub commit: String,

    /// List of proxy names tested.
    pub proxies: Vec<String>,

    /// Scenario configurations used for this run.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, ScenarioSettings>,

    /// Results for each scenario/proxy combination.
    pub results: Vec<ScenarioResults>,

    /// Comparative results (when multiple proxies are tested)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comparisons: Vec<ComparativeResults>,
}

// ---------------------------------------------------------------------------
// Report timestamps
// ---------------------------------------------------------------------------

/// Return the current UTC time in the RFC 3339 format used by benchmark reports.
pub fn utc_timestamp() -> String {
    format_timestamp(SystemTime::now())
}

/// Convert an epoch distance to a signed count so pre-1970 times can be represented.
fn nanos_since_epoch(duration: Duration) -> i128 {
    i128::from(duration.as_secs())
        .saturating_mul(NANOS_PER_SECOND)
        .saturating_add(i128::from(duration.subsec_nanos()))
}

/// Format a Unix timestamp with the report's millisecond, microsecond or nanosecond precision.
fn format_timestamp(time: SystemTime) -> String {
    let nanos = time.duration_since(UNIX_EPOCH).map_or_else(
        |err| nanos_since_epoch(err.duration()).saturating_neg(),
        nanos_since_epoch,
    );
    let seconds = nanos.div_euclid(NANOS_PER_SECOND);
    let (year, month, day) = calendar_date(seconds.div_euclid(86_400));
    let hour = seconds.div_euclid(3_600).rem_euclid(24);
    let minute = seconds.div_euclid(60).rem_euclid(60);
    let second = seconds.rem_euclid(60);
    let fraction = match nanos.rem_euclid(NANOS_PER_SECOND) {
        0 => String::new(),
        value if value % 1_000_000 == 0 => format!(".{:03}", value / 1_000_000),
        value if value % 1_000 == 0 => format!(".{:06}", value / 1_000),
        value => format!(".{value:09}"),
    };
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}{fraction}+00:00")
}

/// Convert a day relative to the Unix epoch to a Gregorian date.
fn calendar_date(days: i128) -> (i128, u8, u128) {
    let cycles = days.div_euclid(DAYS_PER_CYCLE);
    let mut year = 1970_i128.saturating_add(cycles.saturating_mul(400));
    let mut remaining = days.rem_euclid(DAYS_PER_CYCLE).unsigned_abs();
    let february = loop {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let length = if leap { 366 } else { 365 };
        let Some(rest) = remaining.checked_sub(length) else {
            break if leap { 29 } else { 28 };
        };
        year = year.saturating_add(1);
        remaining = rest;
    };

    let mut month = 1_u8;
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30] {
        let Some(rest) = remaining.checked_sub(length) else {
            break;
        };
        month = month.saturating_add(1);
        remaining = rest;
    }
    (year, month, remaining.saturating_add(1))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_timestamps_preserve_fractional_precision() -> Result<(), &'static str> {
        for (nanos, expected) in [
            (0, "1970-01-01T00:00:00+00:00"),
            (1_000_000, "1970-01-01T00:00:00.001+00:00"),
            (1_000, "1970-01-01T00:00:00.000001+00:00"),
            (90_123_123_456_700, "1970-01-02T01:02:03.123456700+00:00"),
        ] {
            let time = UNIX_EPOCH
                .checked_add(Duration::from_nanos(nanos))
                .ok_or("invalid test time")?;
            assert_eq!(format_timestamp(time), expected, "wrong timestamp at {nanos} ns");
        }
        Ok(())
    }

    #[test]
    fn utc_timestamps_before_the_epoch_use_the_previous_day() -> Result<(), &'static str> {
        let time = UNIX_EPOCH
            .checked_sub(Duration::from_millis(1))
            .ok_or("invalid test time")?;
        assert_eq!(
            format_timestamp(time),
            "1969-12-31T23:59:59.999+00:00",
            "the instant just before the epoch should fall in December"
        );
        Ok(())
    }

    #[test]
    fn calendar_dates_follow_gregorian_leap_years() {
        for (days, expected) in [
            (-25_508, (1900, 3, 1)),
            (31, (1970, 2, 1)),
            (365, (1971, 1, 1)),
            (11_016, (2000, 2, 29)),
            (19_783, (2024, 3, 1)),
            (47_541, (2100, 3, 1)),
            (146_097, (2370, 1, 1)),
        ] {
            assert_eq!(calendar_date(days), expected, "wrong date for Unix day {days}");
        }
    }
}
