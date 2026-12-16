use std::{fmt, str::FromStr};

/// A proleptic Gregorian civil date in years 1 through 9999.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CivilDate {
    year: i32,
    month: u8,
    day: u8,
}

impl CivilDate {
    pub const fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        if year < 1 || year > 9999 || day == 0 || day > days_in_month(year, month) {
            return None;
        }
        Some(Self { year, month, day })
    }

    pub const fn parts(self) -> (i32, u8, u8) {
        (self.year, self.month, self.day)
    }

    fn previous(self) -> Option<Self> {
        if self.day > 1 {
            return Self::new(self.year, self.month, self.day - 1);
        }
        let (year, month) = if self.month == 1 {
            (self.year - 1, 12)
        } else {
            (self.year, self.month - 1)
        };
        Self::new(year, month, days_in_month(year, month))
    }
}

const fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    }
}

impl fmt::Display for CivilDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidCivilDate;

impl fmt::Display for InvalidCivilDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Enter a real date as YYYY-MM-DD.")
    }
}

impl std::error::Error for InvalidCivilDate {}

impl FromStr for CivilDate {
    type Err = InvalidCivilDate;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let b = input.as_bytes();
        if b.len() != 10
            || b[4] != b'-'
            || b[7] != b'-'
            || !(0..10)
                .filter(|i| !matches!(i, 4 | 7))
                .all(|i| b[i].is_ascii_digit())
        {
            return Err(InvalidCivilDate);
        }
        let year = input[..4].parse().map_err(|_| InvalidCivilDate)?;
        let month = input[5..7].parse().map_err(|_| InvalidCivilDate)?;
        let day = input[8..].parse().map_err(|_| InvalidCivilDate)?;
        Self::new(year, month, day).ok_or(InvalidCivilDate)
    }
}

/// An ordered date-only interval. Both endpoints are inclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateRange {
    start: CivilDate,
    end: CivilDate,
}

impl DateRange {
    pub fn new(start: CivilDate, end: CivilDate) -> Option<Self> {
        (start <= end).then_some(Self { start, end })
    }

    pub const fn start(self) -> CivilDate {
        self.start
    }

    pub const fn end(self) -> CivilDate {
        self.end
    }

    pub fn contains(self, date: CivilDate) -> bool {
        self.start <= date && date <= self.end
    }

    /// Parse a pair of ISO dates. Two blank fields represent an empty range.
    pub fn from_fields(start: &str, end: &str) -> Result<Option<Self>, DateRangeError> {
        let (start, end) = (start.trim(), end.trim());
        if start.is_empty() && end.is_empty() {
            return Ok(None);
        }
        let start = parse_endpoint(
            start,
            DateRangeError::MissingStart,
            DateRangeError::InvalidStart,
        )?;
        let end = parse_endpoint(end, DateRangeError::MissingEnd, DateRangeError::InvalidEnd)?;
        Self::new(start, end)
            .map(Some)
            .ok_or(DateRangeError::Reversed)
    }
}

fn parse_endpoint(
    value: &str,
    missing: DateRangeError,
    invalid: DateRangeError,
) -> Result<CivilDate, DateRangeError> {
    if value.is_empty() {
        return Err(missing);
    }
    value.parse().map_err(|_| invalid)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateRangeError {
    MissingStart,
    MissingEnd,
    InvalidStart,
    InvalidEnd,
    Reversed,
}

impl fmt::Display for DateRangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MissingStart => "Enter a start date.",
            Self::MissingEnd => "Enter an end date.",
            Self::InvalidStart => "Enter a real start date as YYYY-MM-DD.",
            Self::InvalidEnd => "Enter a real end date as YYYY-MM-DD.",
            Self::Reversed => "End date must be on or after start date.",
        })
    }
}

impl std::error::Error for DateRangeError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateRangePreset {
    Last7Days,
    ThisMonth,
}

impl DateRangePreset {
    /// Last 7 days includes today. This month includes the whole calendar month.
    /// At the lower civil date boundary Last 7 days is clipped to the supported dates.
    pub fn range(self, today: CivilDate) -> DateRange {
        match self {
            Self::Last7Days => DateRange {
                start: (0..6).fold(today, |date, _| date.previous().unwrap_or(date)),
                end: today,
            },
            Self::ThisMonth => DateRange {
                start: CivilDate { day: 1, ..today },
                end: CivilDate {
                    day: days_in_month(today.year, today.month),
                    ..today
                },
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_inclusive_civil_dates() {
        let range = DateRange::from_fields("2023-12-30", "2024-02-29")
            .unwrap()
            .unwrap();
        assert!(range.contains(range.start()));
        assert!(range.contains(range.end()));
        assert!(!range.contains("2024-03-01".parse().unwrap()));
        assert!("2000-02-29".parse::<CivilDate>().is_ok());
        for bad in [
            "1900-02-29",
            "2024-02-30",
            "0000-01-01",
            "2024-1-04",
            "2024-０-01",
        ] {
            assert!(bad.parse::<CivilDate>().is_err(), "{bad}");
        }
        assert_eq!(
            DateRange::from_fields("2024-02-27", ""),
            Err(DateRangeError::MissingEnd)
        );
        assert_eq!(
            DateRange::from_fields("2024-03-01", "2024-02-29"),
            Err(DateRangeError::Reversed)
        );
    }

    #[test]
    fn presets_cross_year_and_include_leap_day() {
        let year = DateRangePreset::Last7Days.range("2024-01-03".parse().unwrap());
        assert_eq!(year.start().to_string(), "2023-12-28");
        assert_eq!(year.end().to_string(), "2024-01-03");
        let feb = DateRangePreset::ThisMonth.range("2024-02-02".parse().unwrap());
        assert_eq!(feb.start().to_string(), "2024-02-01");
        assert_eq!(feb.end().to_string(), "2024-02-29");
        let min = "0001-01-01".parse().unwrap();
        assert_eq!(DateRangePreset::Last7Days.range(min).start(), min);
    }
}
