//! Numbers as text. A missing reading is always a dash, never a zero.

use crate::design_system::components::Stat;

pub const MISSING: &str = "–";

pub fn number(value: Option<f64>, decimals: usize, unit: &str) -> String {
    value.map_or(MISSING.into(), |v| format!("{v:.decimals$}{unit}"))
}

/// A clock with its unit in the name, since the number alone is wide enough.
pub fn clock(megahertz: Option<f64>) -> Stat {
    Stat { name: "MHz", value: number(megahertz, 1, "") }
}

/// Rounded to tens, since the last digit only flickers.
pub fn rpm(value: Option<f64>) -> String {
    match value {
        None => MISSING.into(),
        Some(v) if v < 100.0 => "Off".into(),
        Some(v) => format!("{:.0}", (v / 10.0).round() * 10.0),
    }
}

/// A chip's name without what every name has in common: "AMD Ryzen 7 9800X3D 8-Core
/// Processor" becomes "Ryzen 7 9800X3D".
pub fn product(full: &str) -> String {
    const NOISE: [&str; 5] = ["AMD", "Intel", "NVIDIA", "CPU", "Processor"];
    let plain = full.replace("(R)", " ").replace("(TM)", " ");
    // Qualcomm names the whole chip, its number and then the part of it.
    let plain = match plain.split_once(" - ") {
        Some((_, part)) if part.contains("Adreno") => "Adreno GPU",
        Some((chip, _)) => chip,
        None => &plain,
    };
    let mut words: Vec<_> = plain
        .split_whitespace()
        .take_while(|word| !word.to_lowercase().ends_with("-core") && !matches!(*word, "@" | "with" | "w/"))
        .filter(|word| !NOISE.contains(word))
        .collect();
    // "13th Gen"
    if words.get(1) == Some(&"Gen") {
        words.drain(..2);
    }
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn product_names_are_short() {
        let names = [
            ("AMD Ryzen 7 9800X3D 8-Core Processor", "Ryzen 7 9800X3D"),
            ("AMD Ryzen 7 5700G with Radeon Graphics", "Ryzen 7 5700G"),
            ("13th Gen Intel(R) Core(TM) i7-13700K", "Core i7-13700K"),
            ("Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz", "Core i7-9700K"),
            ("Intel(R) Core(TM) Ultra 7 265K", "Core Ultra 7 265K"),
            ("NVIDIA GeForce RTX 5070", "GeForce RTX 5070"),
            ("AMD Radeon(TM) Graphics", "Radeon Graphics"),
            ("Intel(R) UHD Graphics 770", "UHD Graphics 770"),
            ("Snapdragon(R) X Elite - X1E78100 - Qualcomm(R) Oryon(TM) CPU", "Snapdragon X Elite"),
            ("Snapdragon(R) X Elite - X1E78100 - Qualcomm(R) Adreno(TM) GPU", "Adreno GPU"),
            ("Snapdragon(R) X 10-core X1P64100 @ 3.40 GHz", "Snapdragon X"),
            ("Snapdragon X2 Elite @ 4.03 GHz", "Snapdragon X2 Elite"),
        ];
        for (full, short) in names {
            assert_eq!(product(full), short);
        }
    }

    #[test]
    fn text_forms() {
        assert_eq!(number(Some(57.6), 0, "°"), "58°");
        assert_eq!(number(None, 1, " GB"), "–");
        assert_eq!(rpm(Some(604.1)), "600");
        assert_eq!(rpm(Some(0.0)), "Off");
        assert_eq!(rpm(None), "–");
    }
}
