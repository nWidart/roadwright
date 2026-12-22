//! Words and rounding that the web game and the phones must share.

/// Round as `Math.round` does, so that a figure reads the same as on the web.
pub(crate) fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// The town clock moves six minutes for each second of the simulation.
pub(crate) fn duration(seconds: f64) -> String {
    let minutes = round(seconds * 6.) as i64;
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// An amount with a dollar sign, a real minus sign and commas. A part of a
/// dollar shows only when there is one.
pub(crate) fn dollars(amount: f64) -> String {
    let text = format!("{:.3}", amount.abs());
    let (whole, part) = text.split_once('.').unwrap();
    let part = part.trim_end_matches('0');
    let mut text = String::from(if amount < 0. { "−$" } else { "$" });
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    if !part.is_empty() {
        text = format!("{text}.{part}");
    }
    text
}

/// The same with a plus sign for a gain.
pub(crate) fn signed(amount: f64) -> String {
    let sign = if amount > 0. { "+" } else { "" };
    format!("{sign}{}", dollars(amount))
}

/// A number with one decimal. JavaScript rounds an exact half up, Rust rounds
/// it to the even digit.
pub(crate) fn tenths(value: f64) -> String {
    let half = value * 4. % 4. == 1.;
    format!("{:.1}", if half { value + 0.01 } else { value })
}

/// A share as a percentage with one decimal.
pub(crate) fn percent(share: f32) -> String {
    format!("{}%", tenths(f64::from(share) * 100.))
}

/// A share as a whole percentage.
pub(crate) fn whole_percent(share: f32) -> String {
    format!("{}%", (f64::from(share) * 100.).round())
}

/// "1 car" or "2 cars".
pub(crate) fn count(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// "4 cars held up", from the seconds lost at a junction each minute.
pub(crate) fn held_up(lost: f32) -> String {
    let cars = round(f64::from(lost) / 60.) as u32;
    format!("{} held up", count(cars, "car", "cars"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_and_shares_read_as_on_the_web() {
        assert_eq!(dollars(0.), "$0");
        assert_eq!(dollars(999.), "$999");
        assert_eq!(dollars(-1234567.), "−$1,234,567");
        assert_eq!(dollars(62.5), "$62.5");
        assert_eq!(signed(1000.), "+$1,000");
        assert_eq!(signed(0.), "$0");
        assert_eq!(signed(-80.), "−$80");
        assert_eq!(percent(0.0625), "6.3%");
        assert_eq!(percent(0.9), "90.0%");
        assert_eq!(whole_percent(0.7), "70%");
        assert_eq!(count(1, "car", "cars"), "1 car");
    }

    #[test]
    fn time_reads_as_the_web_writes_it() {
        let read: Vec<_> = [1., 9.9, 10., 45., 120.].map(duration).into();
        assert_eq!(read, ["6 min", "59 min", "1 h", "4 h 30 min", "12 h"]);
    }
}
