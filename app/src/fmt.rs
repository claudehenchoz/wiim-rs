//! How the app writes times and levels, in one place so every screen agrees.

use std::time::Duration;

/// A length or position: "4:12", "1:02:03".
pub fn clock(secs: u32) -> String {
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

/// A track length.
pub fn duration(d: Duration) -> String {
    clock(d.as_secs().min(u64::from(u32::MAX)) as u32)
}

/// Time left, with a true minus sign: "−13:09".
pub fn remaining(secs: u32) -> String {
    format!("\u{2212}{}", clock(secs))
}

/// A level in dB without the unit, with a true minus sign: "+3", "−1", "+1.5", "0".
pub fn db(v: f64) -> String {
    let v = (v * 10.0).round() / 10.0;
    let n = format!("{}", v.abs());
    if v > 0.0 {
        format!("+{n}")
    } else if v < 0.0 {
        format!("\u{2212}{n}")
    } else {
        "0".into()
    }
}

/// Balance as words: "Centre", "L 20", "R 5" (percent towards that side).
pub fn balance(v: f32) -> String {
    let pct = (v.abs() * 100.0).round() as u32;
    match pct {
        0 => "Centre".into(),
        _ if v < 0.0 => format!("L {pct}"),
        _ => format!("R {pct}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_has_no_leading_zero_and_shows_hours() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(252), "4:12");
        assert_eq!(clock(3723), "1:02:03");
        assert_eq!(remaining(789), "\u{2212}13:09");
        assert_eq!(duration(Duration::from_secs(322)), "5:22");
    }

    #[test]
    fn db_uses_a_true_minus_and_drops_trailing_zeros() {
        assert_eq!(db(3.0), "+3");
        assert_eq!(db(-1.0), "\u{2212}1");
        assert_eq!(db(1.5), "+1.5");
        assert_eq!(db(0.04), "0");
    }

    #[test]
    fn balance_names_the_side() {
        assert_eq!(balance(0.0), "Centre");
        assert_eq!(balance(-0.2), "L 20");
        assert_eq!(balance(0.05), "R 5");
    }
}
