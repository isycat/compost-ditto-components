//! Days of the calendar.

use std::fmt;

/// A day of the calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day {
    year: i32,
    month: u32,
    day: u32,
}

impl Day {
    /// This day of this month, 1 to 12, or none where there is no such day.
    pub fn new(year: i32, month: u32, day: u32) -> Option<Self> {
        ((1..=12).contains(&month) && (1..=Self::length_of(year, month)).contains(&day))
            .then_some(Self { year, month, day })
    }

    /// Its year.
    pub const fn year(self) -> i32 {
        self.year
    }

    /// Its month, 1 to 12.
    pub const fn month(self) -> u32 {
        self.month
    }

    /// Its day of the month, from 1.
    pub const fn day(self) -> u32 {
        self.day
    }

    /// The first day of its month.
    #[must_use]
    pub const fn first(self) -> Self {
        Self { day: 1, ..self }
    }

    /// Days since 1 January 1970.
    pub fn number(self) -> i64 {
        // Years counted from March, so that a leap day is a year's last.
        let (month, day) = (i64::from(self.month), i64::from(self.day));
        let year = i64::from(self.year) - i64::from(month <= 2);
        let era = year.div_euclid(400);
        let of_era = year - era * 400;
        let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
        era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
    }

    /// The day `number` days after 1 January 1970.
    pub fn of(number: i64) -> Self {
        let from = number + 719_468;
        let era = from.div_euclid(146_097);
        let of_era = from - era * 146_097;
        let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let month = (5 * of_year + 2) / 153;
        let day = of_year - (153 * month + 2) / 5 + 1;
        let month = if month < 10 { month + 3 } else { month - 9 };
        Self {
            year: (year + era * 400 + i64::from(month <= 2)) as i32,
            month: month as u32,
            day: day as u32,
        }
    }

    /// 0 on a Monday, 6 on a Sunday.
    pub fn weekday(self) -> u32 {
        (self.number() + 3).rem_euclid(7) as u32
    }

    /// The day this many days later.
    #[must_use]
    pub fn plus_days(self, days: i64) -> Self {
        Self::of(self.number() + days)
    }

    /// The same day `months` later, or that month's last where it has no such day.
    #[must_use]
    pub fn plus_months(self, months: i32) -> Self {
        let at = i64::from(self.year) * 12 + i64::from(self.month) - 1 + i64::from(months);
        let year = at.div_euclid(12) as i32;
        let month = at.rem_euclid(12) as u32 + 1;
        Self {
            year,
            month,
            day: self.day.min(Self::length_of(year, month)),
        }
    }

    /// The day `text` writes as year, month and day, or none.
    pub fn read(text: &str) -> Option<Self> {
        let parts: Vec<&str> = text.trim().split(['-', '/', '.', ' ']).collect();
        let [year, month, day] = parts[..] else {
            return None;
        };
        let digits = |part: &str, least, most| {
            let whole = part.bytes().all(|letter| letter.is_ascii_digit());
            let fits = (least..=most).contains(&part.len());
            (whole && fits).then(|| part.parse::<u32>().ok()).flatten()
        };
        Self::new(
            digits(year, 4, 4)? as i32,
            digits(month, 1, 2)?,
            digits(day, 1, 2)?,
        )
    }

    /// How many days the `month` of `year` has.
    pub const fn length_of(year: i32, month: u32) -> u32 {
        match month {
            2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }
}

/// As ISO 8601 writes it: 2026-12-24.
impl fmt::Display for Day {
    fn fmt(&self, into: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(into, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[cfg(test)]
mod tests {
    use super::Day;

    fn day(text: &str) -> Day {
        Day::read(text).expect("a day")
    }

    #[test]
    fn days_are_counted_as_the_calendar_does() {
        assert_eq!(day("1970-01-01").number(), 0);
        assert_eq!(day("2026-12-24").weekday(), 3);
        assert_eq!(day("2024-02-28").plus_days(1).to_string(), "2024-02-29");
        assert_eq!(day("2026-01-31").plus_months(1), day("2026-02-28"));
        assert_eq!(day("2026-01-31").plus_months(-2), day("2025-11-30"));
        for number in (-800_000..800_000).step_by(379) {
            assert_eq!(Day::of(number).number(), number);
        }
    }

    #[test]
    fn a_day_is_read_as_it_is_written_and_no_other_is() {
        assert_eq!(Day::read(" 2026/2/3 "), Day::new(2026, 2, 3));
        for wrong in [
            "2026-02-30",
            "26-02-03",
            "2026-2",
            "2026-02-+3",
            "2026-13-01",
        ] {
            assert_eq!(Day::read(wrong), None, "{wrong}");
        }
    }
}
