//! Days as a date field writes them (`2026-12-10`) and as the data holds them (ms), in the time zone of the device with its summer time.
use js_sys::Date;

/// Year, month from 0, day of `2026-12-10`.
fn parts(text: &str) -> Option<(u32, i32, i32)> {
    let mut p = text.split('-');
    let (y, m, d) = (p.next()?.parse().ok()?, p.next()?.parse::<i32>().ok()?, p.next()?.parse().ok()?);
    (p.next().is_none() && (1970..10_000).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)).then_some((y, m - 1, d))
}

/// The moment the day begins.
pub fn start(text: &str) -> Option<u64> {
    let (y, m, d) = parts(text)?;
    Some(Date::new_with_year_month_day(y, m, d).get_time() as u64)
}

/// The last moment of the day.
pub fn end(text: &str) -> Option<u64> {
    let (y, m, d) = parts(text)?;
    Some(Date::new_with_year_month_day_hr_min_sec_milli(y, m, d, 23, 59, 59, 999).get_time() as u64)
}

/// The day of a moment.
pub fn of(ms: u64) -> String {
    let d = Date::new(&(ms as f64).into());
    format!("{:04}-{:02}-{:02}", d.get_full_year(), d.get_month() + 1, d.get_date())
}

#[cfg(test)]
mod tests {
    use super::parts;

    #[test]
    fn a_day_is_read_once_it_is_whole() {
        assert_eq!(parts("2026-12-10"), Some((2026, 11, 10)));
        // while the year is being typed the field says 0002, 0020, 0202
        for not_yet in ["", "0202-12-10", "2026-13-01", "2026-12", "2026-12-10-1", "heute"] {
            assert_eq!(parts(not_yet), None, "{not_yet}");
        }
    }
}
