//! Human-readable [`Duration`] parsing for CLI options such as
//! `--retry-after`.
//!
//! This replaces the `humantime` crate, which is unmaintained
//! ([RUSTSEC-2026-0542]). It accepts the grammar `humantime::parse_duration`
//! accepted, so an existing command line keeps its meaning: one or more
//! `<integer><unit>` terms, optionally separated by whitespace, summed.
//!
//! | unit | spellings |
//! |---|---|
//! | nanoseconds | `nsec`, `ns` |
//! | microseconds | `usec`, `us`, `µs` |
//! | milliseconds | `msec`, `ms` |
//! | seconds | `seconds`, `second`, `sec`, `s` |
//! | minutes | `minutes`, `minute`, `min`, `m` |
//! | hours | `hours`, `hour`, `hr`, `h` |
//! | days | `days`, `day`, `d` |
//! | weeks | `weeks`, `week`, `w` |
//! | months (30.44 days) | `months`, `month`, `M` |
//! | years (365.25 days) | `years`, `year`, `y` |
//!
//! [RUSTSEC-2026-0542]: https://rustsec.org/advisories/RUSTSEC-2026-0542

use std::time::Duration;

use derive_more::with_trait::{Display, Error};

/// Reason a string is not a duration.
#[expect(
    clippy::module_name_repetitions,
    reason = "`DurationError` reads unambiguously where it is re-exported"
)]
#[derive(Clone, Debug, Display, Eq, Error, PartialEq)]
pub enum DurationError {
    /// The input holds no term at all.
    #[display("value was empty")]
    Empty,

    /// A character where a number was expected.
    #[display("expected number at {_0}")]
    NumberExpected(#[error(not(source))] usize),

    /// A number with no unit after it.
    #[display("time unit needed, for example {_0}sec or {_0}ms")]
    UnitNeeded(#[error(not(source))] String),

    /// A unit spelling this grammar does not know.
    #[display("unknown time unit {_0:?}")]
    UnknownUnit(#[error(not(source))] String),

    /// The sum does not fit a [`Duration`].
    #[display("number is too large")]
    NumberOverflow,
}

/// Nanoseconds in one of each unit.
fn unit_nanos(unit: &str) -> Option<u128> {
    const SEC: u128 = 1_000_000_000;
    Some(match unit {
        "nsec" | "ns" => 1,
        "usec" | "us" | "µs" => 1_000,
        "msec" | "ms" => 1_000_000,
        "seconds" | "second" | "sec" | "s" => SEC,
        "minutes" | "minute" | "min" | "m" => 60 * SEC,
        "hours" | "hour" | "hr" | "h" => 3_600 * SEC,
        "days" | "day" | "d" => 86_400 * SEC,
        "weeks" | "week" | "w" => 604_800 * SEC,
        "months" | "month" | "M" => 2_630_016 * SEC,
        "years" | "year" | "y" => 31_557_600 * SEC,
        _ => return None,
    })
}

/// Parses a human-readable duration such as `500ms`, `2s` or `1h 30min`.
///
/// # Errors
///
/// A [`DurationError`] naming the first term that is not `<integer><unit>`,
/// or [`DurationError::NumberOverflow`] when the sum exceeds [`Duration`].
#[expect(
    clippy::module_name_repetitions,
    reason = "keeps the name `humantime::parse_duration` callers already use"
)]
pub fn parse_duration(input: &str) -> Result<Duration, DurationError> {
    let mut rest = input.char_indices().peekable();
    let mut total: u128 = 0;
    let mut terms = 0usize;

    loop {
        while rest.next_if(|(_, c)| c.is_whitespace()).is_some() {}
        let Some(&(start, first)) = rest.peek() else { break };
        if !first.is_ascii_digit() {
            return Err(DurationError::NumberExpected(start));
        }

        let mut number: u128 = 0;
        let mut digits = String::new();
        while let Some((_, c)) = rest.next_if(|(_, c)| c.is_ascii_digit()) {
            digits.push(c);
            number = number
                .checked_mul(10)
                .and_then(|n| {
                    n.checked_add(u128::from(c.to_digit(10).unwrap_or(0)))
                })
                .ok_or(DurationError::NumberOverflow)?;
        }

        let mut unit = String::new();
        while let Some((_, c)) =
            rest.next_if(|(_, c)| c.is_alphabetic() || *c == 'µ')
        {
            unit.push(c);
        }
        if unit.is_empty() {
            return Err(DurationError::UnitNeeded(digits));
        }
        let per = unit_nanos(&unit).ok_or(DurationError::UnknownUnit(unit))?;

        total = number
            .checked_mul(per)
            .and_then(|n| total.checked_add(n))
            .ok_or(DurationError::NumberOverflow)?;
        terms += 1;
    }

    if terms == 0 {
        return Err(DurationError::Empty);
    }
    let secs = u64::try_from(total / 1_000_000_000)
        .ok()
        .ok_or(DurationError::NumberOverflow)?;
    let nanos = u32::try_from(total % 1_000_000_000)
        .ok()
        .ok_or(DurationError::NumberOverflow)?;
    Ok(Duration::new(secs, nanos))
}

#[cfg(test)]
mod spec {
    use std::time::Duration;

    use super::{DurationError, parse_duration};

    #[test]
    fn parses_each_unit_family() {
        for (input, expected) in [
            ("7ns", Duration::from_nanos(7)),
            ("7nsec", Duration::from_nanos(7)),
            ("7us", Duration::from_micros(7)),
            ("7µs", Duration::from_micros(7)),
            ("7ms", Duration::from_millis(7)),
            ("7msec", Duration::from_millis(7)),
            ("7s", Duration::from_secs(7)),
            ("7sec", Duration::from_secs(7)),
            ("7second", Duration::from_secs(7)),
            ("7seconds", Duration::from_secs(7)),
            ("7m", Duration::from_secs(420)),
            ("7min", Duration::from_secs(420)),
            ("7h", Duration::from_secs(7 * 3_600)),
            ("7hr", Duration::from_secs(7 * 3_600)),
            ("1d", Duration::from_secs(86_400)),
            ("1w", Duration::from_secs(604_800)),
            ("1M", Duration::from_secs(2_630_016)),
            ("1y", Duration::from_secs(31_557_600)),
        ] {
            assert_eq!(parse_duration(input), Ok(expected), "{input}");
        }
    }

    #[test]
    fn sums_terms_with_or_without_whitespace() {
        let expected = Duration::from_secs(5_400);
        assert_eq!(parse_duration("1h 30min"), Ok(expected));
        assert_eq!(parse_duration("1h30m"), Ok(expected));
        assert_eq!(parse_duration("  1h\t30m  "), Ok(expected));
        assert_eq!(
            parse_duration("1s 500ms"),
            Ok(Duration::from_millis(1_500)),
        );
    }

    #[test]
    fn month_and_minute_are_told_apart_by_case() {
        assert_ne!(parse_duration("1M"), parse_duration("1m"));
    }

    #[test]
    fn refuses_what_is_not_a_duration() {
        assert_eq!(parse_duration(""), Err(DurationError::Empty));
        assert_eq!(parse_duration("   "), Err(DurationError::Empty));
        assert_eq!(
            parse_duration("10"),
            Err(DurationError::UnitNeeded("10".into())),
        );
        assert_eq!(
            parse_duration("5 s"),
            Err(DurationError::UnitNeeded("5".into())),
        );
        assert_eq!(
            parse_duration("3fortnights"),
            Err(DurationError::UnknownUnit("fortnights".into())),
        );
        assert_eq!(parse_duration("s"), Err(DurationError::NumberExpected(0)));
        assert_eq!(
            parse_duration("1s -2s"),
            Err(DurationError::NumberExpected(3)),
        );
        assert_eq!(
            parse_duration("1.5s"),
            Err(DurationError::UnitNeeded("1".into())),
        );
    }

    #[test]
    fn refuses_overflow_instead_of_wrapping() {
        assert_eq!(
            parse_duration("99999999999999999999999999999999999999999y"),
            Err(DurationError::NumberOverflow),
        );
        assert_eq!(
            parse_duration("600000000000y"),
            Err(DurationError::NumberOverflow),
        );
    }

    #[test]
    fn displays_an_actionable_message() {
        assert_eq!(
            parse_duration("10").err().map(|e| e.to_string()).as_deref(),
            Some("time unit needed, for example 10sec or 10ms"),
        );
    }
}
