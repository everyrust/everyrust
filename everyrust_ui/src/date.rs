//! Days and times as people write them, without a time zone.

use std::fmt;
use std::str::FromStr;

use everyrust_core::{Command, capability::Operation, command::RequestBuilder};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};
use thiserror::Error;

/// A day in the calendar, such as 24 December 2026.
///
/// It is the same day everywhere: it has no time zone, so a delivery does not move when
/// the user travels. With `serde` and `to_string` it is `2026-12-24`. To show it to the
/// user, use [`Text::date`](crate::Text::date), which writes it as the user does.
///
/// ```
/// # use everyrust_ui::Date;
/// let day = Date::new(2026, 12, 24).unwrap();
/// assert_eq!(day.add_days(8), Date::new(2027, 1, 1).unwrap());
/// assert_eq!(Date::new(2026, 2, 29), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    // In this order, so that an earlier day is less than a later one.
    year: u16,
    month: u8,
    day: u8,
}

/// A time of the day, such as 14:30, without a day or a time zone.
///
/// With `serde` and `to_string` it is `14:30`. To show it to the user, use
/// [`Text::time`](crate::Text::time).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time {
    hour: u8,
    minute: u8,
}

/// What a [`DateRangePicker`](crate::DateRangePicker) shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Days {
    pub first: Date,
    /// Not before `first`.
    pub last: Date,
}

/// The text is not a [`Date`] like `2026-12-24`, or not a [`Time`] like `14:30`.
#[derive(Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("not a date like 2026-12-24 or a time like 14:30")]
pub struct ParseDateError;

const fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Date {
    /// 1 January of the year 1.
    pub const MIN: Self = Self {
        year: 1,
        month: 1,
        day: 1,
    };
    /// 31 December 9999.
    pub const MAX: Self = Self {
        year: 9999,
        month: 12,
        day: 31,
    };

    /// `None` if there is no such day. The first month and the first day are 1.
    #[must_use]
    pub const fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        if year >= 1
            && year <= 9999
            && month >= 1
            && month <= 12
            && day >= 1
            && day <= days_in_month(year, month)
        {
            Some(Self { year, month, day })
        } else {
            None
        }
    }

    #[must_use]
    pub const fn year(self) -> u16 {
        self.year
    }

    /// From 1 to 12.
    #[must_use]
    pub const fn month(self) -> u8 {
        self.month
    }

    /// From 1 to 31.
    #[must_use]
    pub const fn day(self) -> u8 {
        self.day
    }

    /// The day that is `days` later, or earlier if it is negative. It stays between
    /// [`MIN`](Self::MIN) and [`MAX`](Self::MAX).
    #[must_use]
    pub fn add_days(self, days: i32) -> Self {
        Self::from_number(self.number().saturating_add(days))
    }

    /// How many days `other` is later than this one. Negative if it is earlier.
    #[must_use]
    pub fn days_until(self, other: Self) -> i32 {
        other.number() - self.number()
    }

    /// Counts the days, from 1 March of the year 0. With March as the first month, the
    /// day that a leap year adds is the last one.
    fn number(self) -> i32 {
        let month = i32::from(self.month);
        let year = i32::from(self.year) - i32::from(month <= 2);
        let month = (month + 9) % 12;
        365 * year + year / 4 - year / 100
            + year / 400
            + (153 * month + 2) / 5
            + i32::from(self.day)
            - 1
    }

    fn from_number(number: i32) -> Self {
        let number = number.clamp(Self::MIN.number(), Self::MAX.number());
        let era = number / 146_097;
        let day = number % 146_097;
        let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
        let day = day - (365 * year + year / 4 - year / 100);
        let month = (5 * day + 2) / 153;
        let day = day - (153 * month + 2) / 5 + 1;
        let month = if month < 10 { month + 3 } else { month - 9 };
        let year = year + era * 400 + i32::from(month <= 2);
        let part = "a day has small numbers";
        Self {
            year: year.try_into().expect(part),
            month: month.try_into().expect(part),
            day: day.try_into().expect(part),
        }
    }
}

impl Time {
    /// `None` if there is no such time. The hour is from 0 to 23.
    #[must_use]
    pub const fn new(hour: u8, minute: u8) -> Option<Self> {
        if hour < 24 && minute < 60 {
            Some(Self { hour, minute })
        } else {
            None
        }
    }

    /// From 0 to 23.
    #[must_use]
    pub const fn hour(self) -> u8 {
        self.hour
    }

    #[must_use]
    pub const fn minute(self) -> u8 {
        self.minute
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.hour, self.minute)
    }
}

/// A number with exactly this many digits.
fn digits<T: FromStr>(text: &str, count: usize) -> Option<T> {
    let is_number = text.len() == count && text.bytes().all(|b| b.is_ascii_digit());
    is_number.then(|| text.parse().ok()).flatten()
}

impl FromStr for Date {
    type Err = ParseDateError;

    fn from_str(text: &str) -> Result<Self, ParseDateError> {
        let parse = || {
            let (year, rest) = text.split_once('-')?;
            let (month, day) = rest.split_once('-')?;
            Self::new(digits(year, 4)?, digits(month, 2)?, digits(day, 2)?)
        };
        parse().ok_or(ParseDateError)
    }
}

impl FromStr for Time {
    type Err = ParseDateError;

    fn from_str(text: &str) -> Result<Self, ParseDateError> {
        let parse = || {
            let (hour, minute) = text.split_once(':')?;
            Self::new(digits(hour, 2)?, digits(minute, 2)?)
        };
        parse().ok_or(ParseDateError)
    }
}

macro_rules! serde_as_text {
    ($type:ty) => {
        impl Serialize for $type {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $type {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = String::deserialize(deserializer)?;
                text.parse().map_err(D::Error::custom)
            }
        }
    };
}

serde_as_text!(Date);
serde_as_text!(Time);

/// What the user's clock and calendar show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Now {
    pub date: Date,
    pub time: Time,
}

/// Asks for the date and time where the user is.
///
/// ```
/// # use everyrust_core::Command;
/// # use everyrust_ui::{Now, prelude::*};
/// # enum Event { ClockRead(Now) }
/// # let command: Command<UiEffect, Event> =
/// Clock::now().then_send(Event::ClockRead)
/// # ;
/// ```
///
/// An app can stay open for days, so ask again when the date matters, such as when a form
/// opens.
#[derive(Debug, Clone, Copy)]
pub struct Clock;

impl Clock {
    #[must_use]
    pub fn now<Effect, Event>()
    -> RequestBuilder<Effect, Event, impl std::future::Future<Output = Now>>
    where
        Effect: Send + From<everyrust_core::Request<ClockOperation>> + 'static,
        Event: Send + 'static,
    {
        Command::request_from_shell(ClockOperation)
    }
}

/// The request that [`Clock::now`] makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockOperation;

impl Operation for ClockOperation {
    type Output = Now;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn every_day_follows_the_one_before_it() {
        let mut day = Date::MIN;
        let mut count = 0;
        while day < Date::MAX {
            let next = day.add_days(1);
            let expected = Date::new(day.year, day.month, day.day + 1)
                .or_else(|| Date::new(day.year, day.month + 1, 1))
                .or_else(|| Date::new(day.year + 1, 1, 1));
            assert_eq!(Some(next), expected);
            assert_eq!(next.add_days(-1), day);
            day = next;
            count += 1;
        }
        assert_eq!(Date::MIN.days_until(Date::MAX), count);
        assert_eq!(Date::MAX.add_days(1), Date::MAX);
        assert_eq!(Date::MIN.add_days(i32::MIN), Date::MIN);
    }

    #[test]
    fn leap_years_have_one_more_day() {
        assert_eq!(date("2028-02-28").add_days(1), date("2028-02-29"));
        assert_eq!(date("2000-02-28").add_days(1), date("2000-02-29"));
        assert_eq!(date("2100-02-28").add_days(1), date("2100-03-01"));
        assert_eq!(date("2026-12-24").days_until(date("2027-12-24")), 365);
        assert_eq!(date("2026-12-24").days_until(date("2026-12-20")), -4);
    }

    #[test]
    fn only_days_and_times_that_exist_can_be_read() {
        for text in [
            "2026-02-29",
            "2026-13-01",
            "2026-00-10",
            "0000-01-01",
            "2026-1-01",
            "+026-01-01",
            "2026-01-01T00",
            "",
        ] {
            assert_eq!(text.parse::<Date>(), Err(ParseDateError), "{text}");
        }
        for text in ["24:00", "12:60", "1:30", "12:30:00", ""] {
            assert_eq!(text.parse::<Time>(), Err(ParseDateError), "{text}");
        }
        assert_eq!("00:05".parse(), Ok(Time::new(0, 5).unwrap()));
    }

    #[test]
    fn json_has_the_text() {
        let json = r#"["0987-03-04","2026-12-24"]"#;
        let dates: Vec<Date> = serde_json::from_str(json).unwrap();
        assert_eq!(dates, [date("0987-03-04"), date("2026-12-24")]);
        assert_eq!(serde_json::to_string(&dates).unwrap(), json);
        assert_eq!(
            serde_json::to_string(&Time::new(9, 5)).unwrap(),
            r#""09:05""#
        );
        assert!(serde_json::from_str::<Date>(r#""tomorrow""#).is_err());
    }
}
