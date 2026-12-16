//! Time format patterns, with the same letters Windows uses: `HH:mm`, `h:mm tt`, `ddd d MMM`.

/// A wall-clock time in some time zone. `weekday` counts from Sunday = 0, as Windows does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub weekday: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
}

/// Day and month names in the user's language. Days start at Sunday, months at January.
#[derive(Debug, Clone, Default)]
pub struct Names {
    pub days: Vec<String>,
    pub days_short: Vec<String>,
    pub months: Vec<String>,
    pub months_short: Vec<String>,
    pub am: String,
    pub pm: String,
}

#[derive(Debug, PartialEq, Eq)]
enum Token<'a> {
    /// A pattern letter and how many times it repeats.
    Field(char, usize),
    Text(&'a str),
}

/// Splits a pattern into fields and literal text. Text in single quotes is always literal.
fn tokens(pattern: &str) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let mut rest = pattern;
    while let Some(first) = rest.chars().next() {
        if let Some(quoted) = rest.strip_prefix('\'') {
            let end = quoted.find('\'').unwrap_or(quoted.len());
            out.push(Token::Text(&quoted[..end]));
            rest = quoted.get(end + 1..).unwrap_or("");
        } else if "HhmstdMy".contains(first) {
            let count = rest.chars().take_while(|c| *c == first).count();
            out.push(Token::Field(first, count));
            rest = &rest[count..];
        } else {
            let len = first.len_utf8();
            out.push(Token::Text(&rest[..len]));
            rest = &rest[len..];
        }
    }
    out
}

/// Whether the pattern shows seconds, so the clock has to update every second instead of every minute.
pub fn shows_seconds(pattern: &str) -> bool {
    tokens(pattern).iter().any(|t| matches!(t, Token::Field('s', _)))
}

pub fn format(pattern: &str, at: &Moment, names: &Names) -> String {
    let name = |list: &[String], index: u16| list.get(usize::from(index)).cloned().unwrap_or_default();
    let number = |value: u16, count: usize| if count > 1 { format!("{value:02}") } else { value.to_string() };
    let hour12 = if at.hour.is_multiple_of(12) { 12 } else { at.hour % 12 };
    let half = if at.hour < 12 { &names.am } else { &names.pm };

    tokens(pattern)
        .into_iter()
        .map(|token| match token {
            Token::Text(text) => text.to_string(),
            Token::Field('H', n) => number(at.hour, n),
            Token::Field('h', n) => number(hour12, n),
            Token::Field('m', n) => number(at.minute, n),
            Token::Field('s', n) => number(at.second, n),
            Token::Field('t', 1) => half.chars().take(1).collect(),
            Token::Field('t', _) => half.clone(),
            Token::Field('d', n @ 1..=2) => number(at.day, n),
            Token::Field('d', 3) => name(&names.days_short, at.weekday),
            Token::Field('d', _) => name(&names.days, at.weekday),
            Token::Field('M', n @ 1..=2) => number(at.month, n),
            Token::Field('M', 3) => name(&names.months_short, at.month.wrapping_sub(1)),
            Token::Field('M', _) => name(&names.months, at.month.wrapping_sub(1)),
            Token::Field('y', 1..=2) => format!("{:02}", at.year % 100),
            Token::Field(_, _) => format!("{:04}", at.year),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Names {
        let list = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        Names {
            days: list("Sunday Monday Tuesday Wednesday Thursday Friday Saturday"),
            days_short: list("Sun Mon Tue Wed Thu Fri Sat"),
            months: list(
                "January February March April May June July August September October November December",
            ),
            months_short: list("Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec"),
            am: "AM".into(),
            pm: "PM".into(),
        }
    }

    fn at(hour: u16, minute: u16) -> Moment {
        Moment { year: 2026, month: 12, day: 7, weekday: 1, hour, minute, second: 9 }
    }

    #[test]
    fn formats_24_hour_and_12_hour_times() {
        assert_eq!(format("HH:mm", &at(9, 5), &names()), "09:05");
        assert_eq!(format("H:mm:ss", &at(9, 5), &names()), "9:05:09");
        assert_eq!(format("h:mm tt", &at(0, 5), &names()), "12:05 AM");
        assert_eq!(format("hh:mm t", &at(12, 0), &names()), "12:00 P");
        assert_eq!(format("h:mm tt", &at(23, 59), &names()), "11:59 PM");
    }

    #[test]
    fn formats_dates() {
        assert_eq!(format("ddd d MMM", &at(0, 0), &names()), "Mon 7 Dec");
        assert_eq!(format("dddd, dd MMMM yyyy", &at(0, 0), &names()), "Monday, 07 December 2026");
        assert_eq!(format("dd.MM.yy", &at(0, 0), &names()), "07.12.26");
    }

    #[test]
    fn keeps_quoted_and_foreign_text() {
        assert_eq!(format("HH'h'mm", &at(9, 5), &names()), "09h05");
        assert_eq!(format("HH時mm", &at(9, 5), &names()), "09時05");
        assert_eq!(format("HH 'oops", &at(9, 5), &names()), "09 oops");
    }

    #[test]
    fn missing_names_do_not_panic() {
        assert_eq!(format("ddd MMMM tt", &at(9, 5), &Names::default()), "  ");
    }

    #[test]
    fn detects_seconds_only_as_a_field() {
        assert!(shows_seconds("HH:mm:ss"));
        assert!(!shows_seconds("HH:mm"));
        assert!(!shows_seconds("HH:mm 's'"));
    }
}
