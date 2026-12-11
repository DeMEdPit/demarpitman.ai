//! Dates with a stated precision: a day, a month, a year, or planned (no date).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precision {
    Day,
    Month,
    Year,
    Planned,
}

impl Precision {
    pub fn name(self) -> &'static str {
        match self {
            Precision::Day => "day",
            Precision::Month => "month",
            Precision::Year => "year",
            Precision::Planned => "planned",
        }
    }
}

/// Month and day are 0 when not known. Ordering puts a less precise date at
/// the start of its period: "2026" sorts before "2026-01", which sorts
/// before "2026-01-01".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct When {
    pub y: i32,
    pub m: u8,
    pub d: u8,
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn days_in(y: i32, m: u8) -> u8 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn num(s: &str, len: usize) -> Option<u32> {
    if s.len() == len && s.bytes().all(|b| b.is_ascii_digit()) {
        s.parse().ok()
    } else {
        None
    }
}

/// A full calendar date, YYYY-MM-DD.
pub fn parse_day(s: &str) -> Option<When> {
    let p: Vec<&str> = s.split('-').collect();
    if p.len() != 3 {
        return None;
    }
    let (y, m, d) = (
        num(p[0], 4)? as i32,
        num(p[1], 2)? as u8,
        num(p[2], 2)? as u8,
    );
    if !(1..=12).contains(&m) || d < 1 || d > days_in(y, m) {
        return None;
    }
    Some(When { y, m, d })
}

pub fn parse(precision: &str, date: Option<&str>) -> Result<(Precision, Option<When>), String> {
    let p = match precision {
        "day" => Precision::Day,
        "month" => Precision::Month,
        "year" => Precision::Year,
        "planned" => Precision::Planned,
        other => {
            return Err(format!(
                "precision \"{other}\" is not one of day, month, year, planned"
            ))
        }
    };
    let when = match (p, date) {
        (Precision::Planned, None) => return Ok((p, None)),
        (Precision::Planned, Some(_)) => {
            return Err("a planned entry has no date; set date to null".into())
        }
        (_, None) => return Err(format!("a {} entry needs a date", p.name())),
        (Precision::Day, Some(s)) => {
            parse_day(s).ok_or("date must be YYYY-MM-DD, a real calendar day")?
        }
        (Precision::Month, Some(s)) => {
            let parts: Vec<&str> = s.split('-').collect();
            let ok = parts.len() == 2;
            let y = if ok { num(parts[0], 4) } else { None };
            let m = if ok { num(parts[1], 2) } else { None };
            match (y, m) {
                (Some(y), Some(m)) if (1..=12).contains(&m) => When {
                    y: y as i32,
                    m: m as u8,
                    d: 0,
                },
                _ => return Err("date must be YYYY-MM for month precision".into()),
            }
        }
        (Precision::Year, Some(s)) => When {
            y: num(s, 4).ok_or("date must be YYYY for year precision")? as i32,
            m: 0,
            d: 0,
        },
    };
    Ok((p, Some(when)))
}

impl When {
    /// Inside a year: "29 Nov", "Nov", "2026".
    pub fn short(&self) -> String {
        match (self.m, self.d) {
            (0, _) => self.y.to_string(),
            (m, 0) => MONTHS[m as usize - 1].to_string(),
            (m, d) => format!("{d} {}", MONTHS[m as usize - 1]),
        }
    }
    /// With the year: "29 Nov 2026", "Nov 2026", "2026".
    pub fn long(&self) -> String {
        match (self.m, self.d) {
            (0, _) => self.y.to_string(),
            (m, 0) => format!("{} {}", MONTHS[m as usize - 1], self.y),
            (m, d) => format!("{d} {} {}", MONTHS[m as usize - 1], self.y),
        }
    }
    /// For the feed, which needs a full timestamp: the first day of the period.
    pub fn rfc3339(&self) -> String {
        format!(
            "{:04}-{:02}-{:02}T00:00:00Z",
            self.y,
            self.m.max(1),
            self.d.max(1)
        )
    }
}

/// Today's date from the clock, as YYYY-MM-DD. Used only by the approval
/// sheet, never by the build, so the build stays reproducible.
pub fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    // Civil date from days since 1970-01-01 (Howard Hinnant's method).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats() {
        let (_, w) = parse("day", Some("2026-11-29")).unwrap();
        let w = w.unwrap();
        assert_eq!(
            (w.short(), w.long()),
            ("29 Nov".into(), "29 Nov 2026".into())
        );
        let (_, w) = parse("month", Some("2026-08")).unwrap();
        assert_eq!(w.unwrap().long(), "Aug 2026");
        let (_, w) = parse("year", Some("2017")).unwrap();
        assert_eq!(w.unwrap().short(), "2017");
        assert_eq!(parse("planned", None).unwrap(), (Precision::Planned, None));
    }

    #[test]
    fn rejects_bad_dates() {
        assert!(parse("day", Some("2026-02-29")).is_err());
        assert!(parse("day", Some("2024-02-29")).is_ok());
        assert!(parse("day", Some("2026-13-01")).is_err());
        assert!(parse("day", Some("2026-9-1")).is_err());
        assert!(parse("month", Some("2026-08-01")).is_err());
        assert!(parse("year", Some("26")).is_err());
        assert!(parse("planned", Some("2027")).is_err());
        assert!(parse("day", None).is_err());
        assert!(parse("soon", None).is_err());
    }

    #[test]
    fn order_puts_vaguer_dates_first_in_their_period() {
        let y = When {
            y: 2026,
            m: 0,
            d: 0,
        };
        let m = When {
            y: 2026,
            m: 9,
            d: 0,
        };
        let d = When {
            y: 2026,
            m: 9,
            d: 3,
        };
        assert!(y < m && m < d);
    }

    #[test]
    fn today_is_a_real_date() {
        assert!(parse_day(&today()).is_some());
    }
}
