// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! Units, compared and converted: spellings of one unit are the same unit, and
//! only units of mass convert.

/// A unit's one spelling: "ug", "mcg" and "micrograms" are all "µg". Logged
/// units are never rewritten; this is only for comparing them.
pub fn canon_unit(u: &str) -> String {
    let u = u.trim().to_lowercase();
    match u.as_str() {
        "ug" | "mcg" | "μg" | "µg" | "microgram" | "micrograms" => "µg".into(),
        "milligram" | "milligrams" => "mg".into(),
        "gram" | "grams" => "g".into(),
        _ => u,
    }
}

/// Units that are the same unit spelled differently.
pub fn unit_eq(a: &str, b: &str) -> bool {
    canon_unit(a) == canon_unit(b)
}

/// Is `unit` a unit of mass (µg, mg, g, however spelled)?
pub fn is_mass_unit(unit: &str) -> bool {
    micrograms_per(unit).is_some()
}

/// Micrograms in one of `unit`, for units of mass. `None` for anything else
/// (tab, drop, hit, ml, drink…), which never converts.
fn micrograms_per(unit: &str) -> Option<f64> {
    match canon_unit(unit).as_str() {
        "µg" => Some(1.0),
        "mg" => Some(1_000.0),
        "g" => Some(1_000_000.0),
        _ => None,
    }
}

/// `amount` of `from` in `to`: as is when they're one unit, converted when both
/// are units of mass, else `None`. Rounded to 12 significant digits so 0.6 g
/// doesn't come out as 0.6000000000000001.
pub fn in_unit(amount: f64, from: &str, to: &str) -> Option<f64> {
    if unit_eq(from, to) {
        return Some(amount);
    }
    Some(round12(amount * micrograms_per(from)? / micrograms_per(to)?))
}

/// `v` to 12 significant digits, so arithmetic noise doesn't show.
pub fn round12(v: f64) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return v;
    }
    let scale = 10f64.powi(12 - v.abs().log10().ceil() as i32);
    (v * scale).round() / scale
}
