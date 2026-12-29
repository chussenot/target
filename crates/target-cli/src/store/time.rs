//! The time of an ingest, and the clock that tells it.
//!
//! The store never reads the system clock itself: every operation that records a time takes
//! a [`Clock`], so a test passes a fixed one and gets the same files on every run.

use std::fmt;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

/// The last millisecond of the year 9999, in milliseconds since the Unix epoch.
const MAX_UNIX_MILLIS: u64 = 253_402_300_799_999;

const MILLIS_PER_SECOND: u64 = 1_000;
const MILLIS_PER_DAY: u64 = 86_400_000;

/// The length of `2026-12-29T10:00:00.000Z`.
const TEXT_LENGTH: usize = 24;

/// Why a text or a number is not a [`Timestamp`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TimestampError {
    /// The text is not in the one format the store writes.
    #[error("`{0}` is not a time of the form 2026-12-29T10:00:00.000Z")]
    Malformed(String),
    /// The time is after the year 9999.
    #[error("{0} milliseconds since the Unix epoch is after the year 9999")]
    OutOfRange(u64),
}

/// A UTC time with millisecond precision, between 1970 and 9999.
///
/// It is written in one format only, `2026-12-29T10:00:00.000Z`: RFC 3339, always UTC,
/// always three fractional digits. Two timestamps therefore order the same way as their
/// texts do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp {
    unix_millis: u64,
}

impl Timestamp {
    /// The Unix epoch, `1970-01-01T00:00:00.000Z`.
    pub const UNIX_EPOCH: Self = Self { unix_millis: 0 };

    /// The last millisecond of the year 9999.
    pub const MAX: Self = Self {
        unix_millis: MAX_UNIX_MILLIS,
    };

    /// The time `unix_millis` milliseconds after the Unix epoch.
    ///
    /// # Errors
    ///
    /// [`TimestampError::OutOfRange`] when that is after the year 9999.
    pub const fn from_unix_millis(unix_millis: u64) -> Result<Self, TimestampError> {
        if unix_millis <= MAX_UNIX_MILLIS {
            Ok(Self { unix_millis })
        } else {
            Err(TimestampError::OutOfRange(unix_millis))
        }
    }

    /// The milliseconds since the Unix epoch.
    #[must_use]
    pub const fn unix_millis(self) -> u64 {
        self.unix_millis
    }
}

/// The year, month and day of the day `days` after 1970-01-01, in the proleptic Gregorian
/// calendar. The era arithmetic is the usual one for civil dates, shifted so that a year
/// starts in March and the leap day comes last.
const fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

/// The number of days from 1970-01-01 to the given date, which must not be before it. The
/// inverse of [`civil_from_days`].
const fn days_from_civil(year: u64, month: u64, day: u64) -> u64 {
    let shifted_year = if month <= 2 { year - 1 } else { year };
    let era = shifted_year / 400;
    let year_of_era = shifted_year % 400;
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = civil_from_days(self.unix_millis / MILLIS_PER_DAY);
        let of_day = self.unix_millis % MILLIS_PER_DAY;
        let seconds = of_day / MILLIS_PER_SECOND;
        write!(
            f,
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
            seconds / 3_600,
            seconds / 60 % 60,
            seconds % 60,
            of_day % MILLIS_PER_SECOND,
        )
    }
}

/// The decimal number written in `digits`, when every byte is a digit.
fn number(digits: &[u8]) -> Option<u64> {
    digits.iter().try_fold(0_u64, |value, byte| {
        byte.is_ascii_digit()
            .then(|| value * 10 + u64::from(byte - b'0'))
    })
}

impl FromStr for Timestamp {
    type Err = TimestampError;

    /// Reads the one format [`Timestamp`] is written in, and nothing else: a time the store
    /// did not write is refused rather than guessed at.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let malformed = || TimestampError::Malformed(text.to_owned());
        let bytes = text.as_bytes();
        let punctuation = [
            (4, b'-'),
            (7, b'-'),
            (10, b'T'),
            (13, b':'),
            (16, b':'),
            (19, b'.'),
            (23, b'Z'),
        ];
        if bytes.len() != TEXT_LENGTH || punctuation.iter().any(|&(at, byte)| bytes[at] != byte) {
            return Err(malformed());
        }
        let field = |from: usize, to: usize| number(&bytes[from..to]).ok_or_else(malformed);
        let year = field(0, 4)?;
        let month = field(5, 7)?;
        let day = field(8, 10)?;
        let hour = field(11, 13)?;
        let minute = field(14, 16)?;
        let second = field(17, 19)?;
        let millis = field(20, 23)?;
        if year < 1970 || !(1..=12).contains(&month) || day == 0 {
            return Err(malformed());
        }
        if hour > 23 || minute > 59 || second > 59 {
            return Err(malformed());
        }
        let days = days_from_civil(year, month, day);
        // A day the month does not have, such as 30 February, does not come back as itself.
        if civil_from_days(days) != (year, month, day) {
            return Err(malformed());
        }
        let seconds = hour * 3_600 + minute * 60 + second;
        Self::from_unix_millis(days * MILLIS_PER_DAY + seconds * MILLIS_PER_SECOND + millis)
            .map_err(|_| malformed())
    }
}

/// What tells the store the time of an ingest.
pub trait Clock {
    /// The current time.
    fn now(&self) -> Timestamp;
}

/// The clock of the machine.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    /// The system time, cut to the millisecond. A system time before 1970 reads as the Unix
    /// epoch and one after the year 9999 as [`Timestamp::MAX`]: a wrong clock gives a wrong
    /// time, not a failed ingest.
    fn now(&self) -> Timestamp {
        let unix_millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_millis());
        u64::try_from(unix_millis)
            .ok()
            .and_then(|unix_millis| Timestamp::from_unix_millis(unix_millis).ok())
            .unwrap_or(Timestamp::MAX)
    }
}

/// A clock that always tells the same time, for tests and for replaying an ingest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedClock(pub Timestamp);

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn millis(unix_millis: u64) -> Timestamp {
        Timestamp::from_unix_millis(unix_millis).expect("in range")
    }

    #[test]
    fn a_timestamp_is_written_as_rfc_3339_utc_with_milliseconds() {
        assert_eq!(
            Timestamp::UNIX_EPOCH.to_string(),
            "1970-01-01T00:00:00.000Z"
        );
        assert_eq!(
            millis(951_782_400_000).to_string(),
            "2000-02-29T00:00:00.000Z"
        );
        assert_eq!(
            millis(1_798_538_400_007).to_string(),
            "2026-12-29T10:00:00.007Z"
        );
        assert_eq!(Timestamp::MAX.to_string(), "9999-12-31T23:59:59.999Z");
    }

    #[test]
    fn a_written_timestamp_reads_back_as_itself() {
        // One instant every 97 days and a bit, across leap years and century boundaries.
        let mut unix_millis = 0;
        while unix_millis <= MAX_UNIX_MILLIS {
            let timestamp = millis(unix_millis);
            assert_eq!(timestamp.to_string().parse(), Ok(timestamp));
            unix_millis += 97 * MILLIS_PER_DAY + 3_723_004;
        }
    }

    #[test]
    fn timestamps_order_as_their_texts_do() {
        let earlier = millis(1_798_538_400_000);
        let later = millis(1_798_538_400_001);
        assert!(earlier < later);
        assert!(earlier.to_string() < later.to_string());
    }

    #[test]
    fn any_other_format_is_refused() {
        for text in [
            "",
            "2026-12-29T10:00:00Z",
            "2026-12-29T10:00:00.000+00:00",
            "2026-12-29 10:00:00.000Z",
            "2026-02-30T10:00:00.000Z",
            "2026-13-01T10:00:00.000Z",
            "2026-12-00T10:00:00.000Z",
            "2026-12-29T24:00:00.000Z",
            "2026-12-29T10:60:00.000Z",
            "2026-12-29T10:00:60.000Z",
            "1969-12-31T23:59:59.999Z",
            "2026-12-29T10:00:00.00xZ",
            "2026-12-29T10:00:00.000Zé",
        ] {
            assert_eq!(
                text.parse::<Timestamp>(),
                Err(TimestampError::Malformed(text.to_owned())),
                "{text}"
            );
        }
    }

    #[test]
    fn a_time_after_the_year_9999_is_refused() {
        assert_eq!(
            Timestamp::from_unix_millis(MAX_UNIX_MILLIS + 1),
            Err(TimestampError::OutOfRange(MAX_UNIX_MILLIS + 1))
        );
    }

    #[test]
    fn the_system_clock_tells_a_time_in_range() {
        let now = SystemClock.now();
        assert!(now > Timestamp::UNIX_EPOCH && now <= Timestamp::MAX);
    }
}
