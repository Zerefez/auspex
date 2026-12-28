//! Numbers as text. A missing reading is always a dash, never a zero.

pub const MISSING: &str = "–";

pub fn number(value: Option<f64>, decimals: usize, unit: &str) -> String {
    value.map_or(MISSING.into(), |v| format!("{v:.decimals$}{unit}"))
}

/// Rounded to tens, since the last digit only flickers.
pub fn rpm(value: Option<f64>) -> String {
    match value {
        None => MISSING.into(),
        Some(v) if v < 100.0 => "Off".into(),
        Some(v) => format!("{:.0}", (v / 10.0).round() * 10.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_forms() {
        assert_eq!(number(Some(57.6), 0, "°"), "58°");
        assert_eq!(number(None, 1, " GB"), "–");
        assert_eq!(rpm(Some(604.1)), "600");
        assert_eq!(rpm(Some(0.0)), "Off");
        assert_eq!(rpm(None), "–");
    }
}
