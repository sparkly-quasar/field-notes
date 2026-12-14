// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! What the checker says about doses with their amounts: the pair check, plus
//! what each amount adds ([`crate::profiles`]), plus the day's total for the few
//! substances where that's the danger ([`crate::daily`]). The app calls these
//! over its journal; the web demo calls them over the doses on its page, so a
//! dose logged in either gets the same warnings.

use crate::check::{session_warnings, Reference, TimedDose};
use crate::daily::{daily_warning, has_limit, Timed};
use crate::interactions::Warning;
use crate::profiles::{profile, Profile};
use crate::units::{in_unit, is_mass_unit};
use serde::Deserialize;

/// A dose as logged. `at_min` is minutes since the epoch, `None` when its time
/// couldn't be read.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct LoggedDose {
    pub substance_name: String,
    #[serde(default)]
    pub amount: Option<f64>,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub route: String,
    #[serde(default)]
    pub form: String,
    #[serde(default)]
    pub per_unit: Option<f64>,
    #[serde(default)]
    pub per_unit_unit: String,
    pub at_min: Option<f64>,
}

/// An amount as it counts: capsules or tablets with an amount each count as
/// their weight in all.
pub fn total<'a>(amount: Option<f64>, unit: &'a str, per_unit: Option<f64>, per_unit_unit: &'a str) -> (Option<f64>, &'a str) {
    if per_unit.is_some() && !is_mass_unit(unit) {
        (amount.zip(per_unit).map(|(n, e)| n * e), per_unit_unit)
    } else {
        (amount, unit)
    }
}

impl LoggedDose {
    fn total(&self) -> (Option<f64>, &str) {
        total(self.amount, &self.unit, self.per_unit, &self.per_unit_unit)
    }

    pub fn profile(&self, r: &impl Reference) -> Option<Profile> {
        let (amount, unit) = self.total();
        profile(r, &self.substance_name, amount, unit, &self.route, &self.form)
    }

    fn mg(&self) -> Option<f64> {
        let (amount, unit) = self.total();
        amount.and_then(|a| in_unit(a, unit, "mg")).filter(|_| is_mass_unit(unit))
    }
}

/// A dose as the profile context needs it: its name, when, and its profile.
pub struct ProfiledDose {
    pub name: String,
    pub at_min: Option<f64>,
    pub profile: Option<Profile>,
}

/// What doses' amounts add to the checker ([`crate::profiles`]): each
/// dose's own caution (diphenhydramine at deliriant amounts, DXM's third plateau
/// and up), and for kratom, what it's doing alongside whatever else was taken
/// within six hours of it. Used by an entry's own check and by the wider check
/// across entries, so both say the same. Only ever adds: a profile never softens
/// or removes a warning.
pub fn profile_context(r: &impl Reference, doses: &[ProfiledDose], warnings: &mut Vec<Warning>) {
    let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
    for d in doses {
        let Some(p) = &d.profile else { continue };
        if let Some(c) = &p.caution {
            if !warnings.iter().any(|w| w.message == *c && same(&w.a, &d.name)) {
                warnings.push(Warning { severity: "caution", a: d.name.clone(), b: String::new(), message: c.clone(), advice: vec![] });
            }
        }
        if !same(&d.name, "kratom") {
            continue;
        }
        for o in doses {
            if same(&o.name, "kratom") {
                continue;
            }
            let near = match (d.at_min, o.at_min) {
                (Some(a), Some(b)) => (a - b).abs() <= 360.0,
                _ => true,
            };
            if !near {
                continue;
            }
            let classes = r.classes(&o.name);
            let has = |c: &str| classes.iter().any(|x| x == c);
            let (extra, severity) = match p.key.as_str() {
                "opioid" if has("depressant") || has("opioid") || has("benzodiazepine") => (
                    "At this amount kratom acts more like an opioid, which adds to the sedation and slowed breathing.",
                    "caution",
                ),
                "stimulating" if has("stimulant") => (
                    "At this amount kratom tends to be stimulating, though on its own it doesn't usually raise anxiety. With another stimulant, some people find it takes the edge off and need less of the stimulant; for others the effects add up: irritability, anxiety and trouble sleeping. If you combine them, start with less of each.",
                    "note",
                ),
                _ => continue,
            };
            let pair = |w: &Warning| (same(&w.a, &d.name) && same(&w.b, &o.name)) || (same(&w.b, &d.name) && same(&w.a, &o.name));
            if warnings.iter().any(pair) {
                for w in warnings.iter_mut().filter(|w| pair(w)) {
                    if !w.message.contains(extra) {
                        w.message = format!("{} {extra}", w.message.trim_end());
                    }
                }
            } else {
                warnings.push(Warning { severity, a: d.name.clone(), b: o.name.clone(), message: extra.into(), advice: vec![] });
            }
        }
    }
}

/// Whether what `name` means has a daily limit.
pub fn has_daily_limit(r: &impl Reference, name: &str) -> bool {
    r.lookup(name).is_some_and(|i| has_limit(&i.name))
}

/// The daily-limit warning for a dose just logged as `logged_as` at `new_at`,
/// given every dose that counts with it (the new one included; any substance,
/// the others are left out here).
pub fn daily_limit(r: &impl Reference, logged_as: &str, new_at: f64, doses: &[LoggedDose]) -> Option<Warning> {
    let info = r.lookup(logged_as).filter(|i| has_limit(&i.name))?;
    // Names resolved once each: "Tylenol" and "acetaminophen" are the same entry.
    let mut same: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
    let mut counted = Vec::new();
    for d in doses {
        let Some(at_min) = d.at_min.filter(|at| (at - new_at).abs() <= 24.0 * 60.0) else { continue };
        let is = *same
            .entry(d.substance_name.trim().to_lowercase())
            .or_insert_with(|| r.lookup(&d.substance_name).is_some_and(|i| i.name.eq_ignore_ascii_case(&info.name)));
        if is {
            counted.push(Timed { at_min, mg: d.mg() });
        }
    }
    daily_warning(&info.name, logged_as, &counted, new_at)
}

/// The pair check over timed doses, with what their amounts add: the app's
/// timed `check_combo`.
pub fn timed_warnings(r: &impl Reference, doses: &[LoggedDose]) -> Vec<Warning> {
    let timed: Vec<TimedDose> = doses
        .iter()
        .map(|d| TimedDose { name: d.substance_name.clone(), route: d.route.clone(), at_min: d.at_min })
        .collect();
    let mut warnings = session_warnings(r, &timed);
    let profiled: Vec<ProfiledDose> = doses
        .iter()
        .map(|d| ProfiledDose { name: d.substance_name.clone(), at_min: d.at_min, profile: d.profile(r) })
        .collect();
    profile_context(r, &profiled, &mut warnings);
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::MemReference;

    fn reference() -> MemReference {
        MemReference::new(crate::pw::parse_slim(include_str!("../../resources/dosewiki.json")).unwrap())
    }

    fn dose(name: &str, amount: f64, unit: &str, hours: f64) -> LoggedDose {
        LoggedDose {
            substance_name: name.into(),
            amount: Some(amount),
            unit: unit.into(),
            route: "oral".into(),
            at_min: Some(hours * 60.0),
            ..Default::default()
        }
    }

    #[test]
    fn a_days_total_counts_every_name_and_tablets_by_strength() {
        let r = reference();
        let tablets = LoggedDose { per_unit: Some(500.0), per_unit_unit: "mg".into(), ..dose("Tylenol", 2.0, "tablets", 0.0) };
        let doses = [tablets, dose("acetaminophen", 1.0, "g", 5.0), dose("Paracetamol", 1000.0, "mg", 10.0), dose("Caffeine", 100.0, "mg", 10.0)];
        let w = daily_limit(&r, "Paracetamol", 600.0, &doses).unwrap();
        assert_eq!(w.severity, "caution");
        assert!(w.message.contains("3 g of acetaminophen"), "{}", w.message);
        assert!(daily_limit(&r, "Caffeine", 600.0, &doses).is_none());
    }

    #[test]
    fn timed_warnings_say_what_an_amount_adds() {
        let r = reference();
        let w = timed_warnings(&r, &[dose("Kratom", 7.0, "g", 0.0), dose("Alcohol", 2.0, "drinks", 1.0)]);
        assert!(w.iter().any(|w| w.message.contains("acts more like an opioid")), "{w:?}");
        // And a dangerous pair is still one.
        let w = timed_warnings(&r, &[dose("MDMA", 100.0, "mg", 0.0), dose("Tramadol", 50.0, "mg", 1.0)]);
        assert!(w.iter().any(|w| w.severity == "danger"));
    }
}
