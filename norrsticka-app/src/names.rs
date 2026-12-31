//! Friendly device names. Identity still uses the bus-reported model.

use crate::target::size_label;

const GENERIC: &[&str] = &[
    "usb",
    "3.2 gen 1",
    "3.2 gen 2",
    "3.1 gen 1",
    "3.1 gen 2",
    "3.0",
    "2.0",
    "mass storage",
    "disk",
];

pub fn friendly_base(vendor: &str, product: &str, fallback_model: &str) -> String {
    let vendor = clean_part(vendor);
    let product = clean_part(product);
    let mut parts = Vec::new();
    if !vendor.is_empty() {
        parts.push(vendor);
    }
    if !product.is_empty() && !parts.iter().any(|p| p.eq_ignore_ascii_case(&product)) {
        parts.push(product);
    }
    if parts.is_empty() {
        let fallback = fallback_model.trim();
        if fallback.is_empty() {
            "USB".into()
        } else {
            fallback.to_string()
        }
    } else {
        parts.join(" ")
    }
}

pub fn display_name(
    vendor: &str,
    product: &str,
    fallback_model: &str,
    place: &str,
    size: u64,
    norrsticka: bool,
    label: &str,
) -> String {
    let mut name = friendly_base(vendor, product, fallback_model);
    let place = place.trim();
    if !place.is_empty() {
        name.push_str(" (");
        name.push_str(place);
        name.push(')');
    }
    name.push_str(" · ");
    name.push_str(&size_label(size));
    if norrsticka {
        name.push_str(" · Norrsticka");
    } else {
        let label = label.trim();
        if !label.is_empty() && !label.eq_ignore_ascii_case("Norrsticka") {
            name.push_str(" · ");
            name.push_str(label);
        }
    }
    name
}

fn clean_part(value: &str) -> String {
    let mut text = value.trim().to_string();
    if text.is_empty() {
        return String::new();
    }
    // Drop generic phrases first, then leftover generic words.
    let phrases = ["3.2 gen 1", "3.2 gen 2", "3.1 gen 1", "3.1 gen 2", "mass storage"];
    for phrase in phrases {
        text = replace_ignore_ascii_case(&text, phrase, " ");
    }
    let words: Vec<String> = text
        .split_whitespace()
        .filter(|word| {
            let lower = word.to_ascii_lowercase();
            !GENERIC.iter().any(|g| *g == lower)
        })
        .map(|word| word.to_string())
        .collect();
    words.join(" ")
}

fn replace_ignore_ascii_case(hay: &str, needle: &str, with: &str) -> String {
    let lower = hay.to_ascii_lowercase();
    let mut out = String::new();
    let mut at = 0;
    while let Some(pos) = lower[at..].find(needle) {
        let start = at + pos;
        out.push_str(&hay[at..start]);
        out.push_str(with);
        at = start + needle.len();
    }
    out.push_str(&hay[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_generic_usb_words_and_keeps_vendor_product() {
        assert_eq!(
            friendly_base("SanDisk", "Extreme USB 3.2 Gen 1", "3.2 Gen 1"),
            "SanDisk Extreme"
        );
        assert_eq!(friendly_base("", "3.2 Gen 1", "3.2 Gen 1"), "3.2 Gen 1");
        assert_eq!(
            friendly_base("Kingston", "DataTraveler Mass Storage Disk", "Disk"),
            "Kingston DataTraveler"
        );
    }

    #[test]
    fn display_includes_letter_size_and_norrsticka() {
        assert_eq!(
            display_name("SanDisk", "Extreme", "3.2 Gen 1", "E:", 250_000_000_000, false, ""),
            "SanDisk Extreme (E:) · 250 GB"
        );
        assert_eq!(
            display_name("SanDisk", "Extreme", "3.2 Gen 1", "E:", 250_000_000_000, true, "Norrsticka"),
            "SanDisk Extreme (E:) · 250 GB · Norrsticka"
        );
    }
}
