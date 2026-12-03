// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! Daily limits: a warning when the doses of one substance in any 24 hours add
//! up to near or past the most that's safe in a day. Only for substances where
//! the day's total is the danger rather than any one dose: acetaminophen
//! (paracetamol), which damages the liver past about 4 g a day, and ibuprofen.
//!
//! | Substance | Note | Caution | Danger |
//! |---|---|---|---|
//! | Paracetamol | | 3 g or more | over 4 g |
//! | Ibuprofen | 900 mg or more | over 1,200 mg | over 3,200 mg |
//!
//! Sources for the figures: the usual adult label maximums. Acetaminophen 4 g in
//! 24 hours (FDA; many US labels now say 3 g); ibuprofen 1,200 mg in 24 hours
//! without a prescription, 3,200 mg on one (FDA labels). **Drafts:** these
//! figures and the wording below are to be approved by the owner and checked by
//! a clinician before release, with the dose profiles' cautions (ROADMAP.md).
//!
//! The window is any 24 hours that holds the new dose, not the calendar day, so
//! a dose at 1am counts with the evening before. Doses with no amount in a unit
//! of mass (tablets with no strength given) can't be added up; when there are
//! some in the window, the warning says the real total is higher.
//!
//! Acetaminophen in combination products (cold and flu remedies, Percocet) isn't
//! counted, since those are logged under their own names. The paracetamol
//! wording says to look for it.

use crate::interactions::Warning;

/// A dose of the substance being checked: when, in minutes, and how much in mg
/// (`None` when its amount can't be read as a mass).
#[derive(Debug, Clone, Copy)]
pub struct Timed {
    pub at_min: f64,
    pub mg: Option<f64>,
}

struct Tier {
    /// The total, in mg, from which this tier applies.
    from_mg: f64,
    /// Whether `from_mg` itself is in the tier (`>=`) or only above it (`>`).
    inclusive: bool,
    severity: &'static str,
    /// `{total}` is replaced with the 24-hour total.
    message: &'static str,
}

/// (reference name, totals shown in grams, tiers from lowest to highest)
const LIMITS: &[(&str, bool, &[Tier])] = &[
    (
        "Paracetamol",
        true,
        &[
            Tier {
                from_mg: 3_000.0,
                inclusive: true,
                severity: "caution",
                message: "You've logged {total} of acetaminophen (paracetamol) in 24 hours, close to the 4 g most adults \
                          shouldn't go over. For many people, including anyone who drinks most days or has liver problems, \
                          3 g is the safer most. Check anything else you take for it too: cold and flu remedies and some \
                          prescription painkillers contain it.",
            },
            Tier {
                from_mg: 4_000.0,
                inclusive: false,
                severity: "danger",
                message: "You've logged {total} of acetaminophen (paracetamol) in 24 hours, more than the 4 g most adults \
                          shouldn't go over. Too much can damage the liver, often with no signs for a day or more, and \
                          treatment works best when it starts early. If you've taken more than you meant to, contact \
                          poison control or a doctor now, even if you feel fine.",
            },
        ],
    ),
    (
        "Ibuprofen",
        false,
        &[
            Tier {
                from_mg: 900.0,
                inclusive: true,
                severity: "note",
                message: "You've logged {total} of ibuprofen in 24 hours. Without a doctor's advice, 1,200 mg in 24 hours \
                          is the usual most.",
            },
            Tier {
                from_mg: 1_200.0,
                inclusive: false,
                severity: "caution",
                message: "You've logged {total} of ibuprofen in 24 hours, more than the 1,200 mg that's the usual most \
                          without a doctor's advice (a doctor may prescribe up to 3,200 mg a day). More raises the risk of \
                          stomach bleeding and kidney strain, especially with alcohol, other anti-inflammatories like \
                          naproxen or aspirin, or when you're dehydrated.",
            },
            Tier {
                from_mg: 3_200.0,
                inclusive: false,
                severity: "danger",
                message: "You've logged {total} of ibuprofen in 24 hours, more than 3,200 mg, the most even a prescribed \
                          daily dose goes to. If you've taken more than you meant to, contact poison control or a doctor.",
            },
        ],
    ),
];

const DAY_MIN: f64 = 24.0 * 60.0;

/// Whether `name` (the reference's name for a substance) has a daily limit.
pub fn has_limit(name: &str) -> bool {
    tiers(name).is_some()
}

fn tiers(name: &str) -> Option<(bool, &'static [Tier])> {
    LIMITS.iter().find(|(n, ..)| n.eq_ignore_ascii_case(name.trim())).map(|(_, g, t)| (*g, *t))
}

/// The warning for a new dose of `reference_name`, logged as `logged_as` at
/// `new_at_min`, given every dose of it within a day either side (the new one
/// included). Reads the heaviest 24 hours that hold the new dose.
pub fn daily_warning(reference_name: &str, logged_as: &str, doses: &[Timed], new_at_min: f64) -> Option<Warning> {
    let (grams, tiers) = tiers(reference_name)?;
    let (total, uncounted) = heaviest_day(doses, new_at_min);
    let tier = tiers.iter().rev().find(|t| if t.inclusive { total >= t.from_mg } else { total > t.from_mg })?;
    let mut message = tier.message.replace("{total}", &fmt_mg(total, grams));
    match uncounted {
        0 => {}
        1 => message.push_str(" One other dose in that time had no amount in mg, so it isn't counted and the real total is higher."),
        n => message.push_str(&format!(
            " {n} other doses in that time had no amount in mg, so they aren't counted and the real total is higher."
        )),
    }
    Some(Warning { severity: tier.severity, a: logged_as.to_string(), b: String::new(), message, advice: vec![] })
}

/// The largest total in mg over a 24-hour window holding `new_at_min`, and how
/// many doses in that window had no amount to count. Every such window's worst
/// case ends on a dose, so only windows ending at a dose from the new one
/// onwards are tried.
fn heaviest_day(doses: &[Timed], new_at_min: f64) -> (f64, usize) {
    let mut best = (0.0, 0);
    for end in doses.iter().map(|d| d.at_min).filter(|&e| e >= new_at_min && e < new_at_min + DAY_MIN) {
        let inside = doses.iter().filter(|d| d.at_min > end - DAY_MIN && d.at_min <= end);
        let (mut total, mut uncounted) = (0.0, 0);
        for d in inside {
            match d.mg {
                Some(mg) => total += mg,
                None => uncounted += 1,
            }
        }
        if total > best.0 || (total == best.0 && uncounted > best.1) {
            best = (total, uncounted);
        }
    }
    best
}

/// "900 mg", "1,600 mg", or in grams from 1 g: "3 g", "4.25 g".
fn fmt_mg(mg: f64, grams: bool) -> String {
    if grams && mg >= 1_000.0 {
        let g = format!("{:.2}", mg / 1_000.0);
        return format!("{} g", g.trim_end_matches('0').trim_end_matches('.'));
    }
    let n = mg.round() as i64;
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{out} mg")
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: f64 = 60.0;

    fn at(hours: f64, mg: f64) -> Timed {
        Timed { at_min: hours * H, mg: Some(mg) }
    }

    fn warn(name: &str, doses: &[Timed], new_h: f64) -> Option<Warning> {
        daily_warning(name, name, doses, new_h * H)
    }

    #[test]
    fn a_normal_days_acetaminophen_says_nothing() {
        let doses = [at(0.0, 1_000.0), at(6.0, 1_000.0)];
        assert!(warn("Paracetamol", &doses, 6.0).is_none());
    }

    #[test]
    fn acetaminophen_near_the_limit_is_a_caution_and_past_it_a_danger() {
        let near = [at(0.0, 1_000.0), at(6.0, 1_000.0), at(12.0, 1_000.0)];
        let w = warn("Paracetamol", &near, 12.0).expect("3 g warns");
        assert_eq!(w.severity, "caution");
        assert!(w.message.contains("3 g of acetaminophen"), "{}", w.message);
        assert!(w.b.is_empty());

        let past = [at(0.0, 1_000.0), at(6.0, 1_000.0), at(12.0, 1_000.0), at(18.0, 1_000.0), at(20.0, 500.0)];
        let w = warn("Paracetamol", &past, 20.0).expect("4.5 g warns");
        assert_eq!(w.severity, "danger");
        assert!(w.message.contains("4.5 g") && w.message.contains("poison control"), "{}", w.message);
    }

    #[test]
    fn exactly_four_grams_is_near_the_limit_not_past_it() {
        let doses = [at(0.0, 1_000.0), at(6.0, 1_000.0), at(12.0, 1_000.0), at(18.0, 1_000.0)];
        assert_eq!(warn("Paracetamol", &doses, 18.0).unwrap().severity, "caution");
    }

    #[test]
    fn the_window_is_24_hours_not_the_calendar_day() {
        // 10pm, 2am, 6am: one night, 3 g, across midnight.
        let doses = [at(22.0, 1_000.0), at(26.0, 1_000.0), at(30.0, 1_000.0)];
        assert!(warn("Paracetamol", &doses, 30.0).is_some());
        // The same doses a day apart each never add up.
        let spread = [at(0.0, 1_000.0), at(25.0, 1_000.0), at(50.0, 1_000.0)];
        assert!(warn("Paracetamol", &spread, 50.0).is_none());
    }

    #[test]
    fn a_dose_logged_late_counts_with_the_doses_after_it() {
        // Backfilling a 1 g dose at hour 2 puts hours 2–20 at 4.5 g.
        let doses = [at(2.0, 1_000.0), at(8.0, 1_000.0), at(14.0, 1_500.0), at(20.0, 1_000.0)];
        assert_eq!(warn("Paracetamol", &doses, 2.0).unwrap().severity, "danger");
    }

    #[test]
    fn ibuprofen_has_three_steps() {
        assert!(warn("Ibuprofen", &[at(0.0, 400.0), at(6.0, 400.0)], 6.0).is_none());
        let s = |doses: &[Timed], h| warn("Ibuprofen", doses, h).unwrap().severity;
        assert_eq!(s(&[at(0.0, 400.0), at(6.0, 400.0), at(9.0, 200.0)], 9.0), "note");
        assert_eq!(s(&[at(0.0, 400.0), at(6.0, 400.0), at(9.0, 400.0)], 9.0), "note");
        assert_eq!(s(&[at(0.0, 800.0), at(6.0, 800.0)], 6.0), "caution");
        assert_eq!(s(&[at(0.0, 800.0), at(6.0, 800.0), at(12.0, 800.0), at(18.0, 800.0), at(20.0, 400.0)], 20.0), "danger");
    }

    #[test]
    fn doses_with_no_mass_are_named_but_not_added() {
        let doses = [at(0.0, 1_000.0), at(6.0, 1_000.0), Timed { at_min: 9.0 * H, mg: None }, at(12.0, 1_000.0)];
        let w = warn("Paracetamol", &doses, 12.0).unwrap();
        assert!(w.message.contains("3 g") && w.message.contains("One other dose"), "{}", w.message);
    }

    #[test]
    fn only_substances_with_a_limit_are_checked() {
        assert!(!has_limit("Caffeine"));
        assert!(has_limit("paracetamol") && has_limit("Ibuprofen"));
        assert!(warn("Caffeine", &[at(0.0, 9_000.0)], 0.0).is_none());
    }

    #[test]
    fn the_warning_carries_the_name_as_logged() {
        let w = daily_warning("Paracetamol", "Tylenol", &[at(0.0, 5_000.0)], 0.0).unwrap();
        assert_eq!(w.a, "Tylenol");
    }

    #[test]
    fn amounts_read_naturally() {
        assert_eq!(fmt_mg(900.0, true), "900 mg");
        assert_eq!(fmt_mg(3_000.0, true), "3 g");
        assert_eq!(fmt_mg(4_250.0, true), "4.25 g");
        assert_eq!(fmt_mg(1_600.0, false), "1,600 mg");
        assert_eq!(fmt_mg(12_800.0, false), "12,800 mg");
    }
}
