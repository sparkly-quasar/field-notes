// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! Named drug combinations: a name people already use for a set of substances
//! taken together ("the Borax combo"), so the checker recognizes it and expands
//! it to its parts, and the UI can show each part against its own reference
//! ranges.
//!
//! The point is harm reduction, not a recipe to follow. A combination here
//! carries plain provenance (where the name comes from, what it is *not*) and a
//! synergy note (why the parts stack poorly with anything added at the peak).
//! Where a community recipe gives a dose figure, it is recorded as *that
//! recipe's* number, to be shown against the dose reference, never as a figure
//! Field Notes endorses. Options a recipe gives no figure for carry no figure
//! here: the reference range stands in its place.
//!
//! Lives in core so the desktop and the phone recognize the same names and show
//! the same parts, and so the combination checker people consult can't quietly
//! know less than the one that runs when a dose is logged.

use crate::interactions::Warning;

/// How a community recipe doses one option, when it gives a figure at all.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum RecipeDose {
    /// `base + span * (intensity / 10)`, intensity on a 0..=10 scale. The recipe
    /// anchors the low end at `base` and adds up to `span` at full intensity.
    Scaled { base: f64, span: f64, unit: &'static str },
    /// A flat figure the recipe does not scale.
    Flat { mg: f64, unit: &'static str },
}

impl RecipeDose {
    /// The recipe's figure at this intensity (0..=10), in the dose's unit. The
    /// intensity is clamped to the scale; a `Flat` dose ignores it.
    pub fn amount(&self, intensity: f64) -> f64 {
        let k = intensity.clamp(0.0, 10.0);
        match *self {
            RecipeDose::Scaled { base, span, .. } => base + span * (k / 10.0),
            RecipeDose::Flat { mg, .. } => mg,
        }
    }

    pub fn unit(&self) -> &'static str {
        match self {
            RecipeDose::Scaled { unit, .. } | RecipeDose::Flat { unit, .. } => unit,
        }
    }
}

/// One choice for a slot: a reference substance, optionally with the recipe's
/// figure for it.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct ComboOption {
    /// The reference's spelling, so lookup and interaction data resolve.
    pub name: &'static str,
    /// Picked first when the combo is expanded with no choice made.
    pub default: bool,
    /// The recipe's figure, or `None` when the recipe gives none (then the
    /// reference range is what the UI shows).
    pub recipe: Option<RecipeDose>,
    /// A short word on this choice, shown by the option.
    pub note: &'static str,
}

/// A role in the combination that one substance fills.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct ComboSlot {
    /// Stable key, for the UI.
    pub role: &'static str,
    pub label: &'static str,
    pub options: &'static [ComboOption],
}

impl ComboSlot {
    fn default_option(&self) -> &ComboOption {
        self.options.iter().find(|o| o.default).unwrap_or(&self.options[0])
    }
}

/// A named combination.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Combo {
    /// The name shown and matched.
    pub name: &'static str,
    /// Other names and spellings people use for the same thing.
    pub aliases: &'static [&'static str],
    pub summary: &'static str,
    /// Where the name comes from, and what it is not. Shown plainly, not buried.
    pub provenance: &'static str,
    /// Why the parts stack poorly with anything added at the peak.
    pub synergy_note: &'static str,
    pub slots: &'static [ComboSlot],
}

impl Combo {
    /// One substance per slot, each slot's default, in slot order.
    pub fn default_components(&self) -> Vec<String> {
        self.slots.iter().map(|s| s.default_option().name.to_string()).collect()
    }

    /// The note the checker surfaces when this combination is recognized:
    /// provenance first, then the synergy warning.
    pub fn note(&self) -> Warning {
        Warning {
            severity: "note",
            a: self.name.to_string(),
            b: String::new(),
            message: format!("{} {}", self.provenance, self.synergy_note),
            advice: vec![],
        }
    }
}

/// The Borax combo and any future named combinations.
pub const COMBOS: &[Combo] = &[BORAX];

const BORAX: Combo = Combo {
    name: "Borax combo",
    aliases: &["borax", "blue bliss", "pink star", "borax molly", "borax mdma"],
    summary: "A community MDMA-substitute stack: a benzofuran releaser, a stimulant, and a short-acting tryptamine, chosen to reconstruct an MDMA-like effect.",
    provenance: "First described in 2014 by a user called Borax on the r/drugs forum; also called Blue Bliss or Pink Star. It is a grey-market recipe, not a validated protocol, and is usually built from unverified research chemicals. 5-MAPB is more potent than MDMA, and the common belief that this stack is safer or less neurotoxic than MDMA is not supported by evidence: animal data show MDMA-like serotonergic changes, and 5-HT2B activity raises a long-term cardiac question. Treat it as at least an MDMA-equivalent serotonergic and cardiovascular load.",
    synergy_note: "The parts are chosen to synergize, so near the peak the stack layers poorly with anything else: a releaser, a stimulant and a tryptamine are already working together on the same systems. Adding more, above all another stimulant or serotonergic, loads an already loaded system.",
    slots: &[
        ComboSlot {
            role: "releaser",
            label: "Benzofuran releaser",
            options: &[ComboOption {
                name: "5-MAPB",
                default: true,
                // The recipe: ((K2/10)*30)+45 mg, with 45 mg its stated floor.
                recipe: Some(RecipeDose::Scaled { base: 45.0, span: 30.0, unit: "mg" }),
                note: "The empathogenic core; more potent than MDMA, so a small figure goes a long way.",
            }],
        },
        ComboSlot {
            role: "stimulant",
            label: "Stimulant",
            options: &[
                ComboOption {
                    name: "2-FMA",
                    default: true,
                    // The recipe: ((K2/10)*10)+15 mg.
                    recipe: Some(RecipeDose::Scaled { base: 15.0, span: 10.0, unit: "mg" }),
                    note: "The recipe's own stimulant; the only one it gives a figure for.",
                },
                ComboOption {
                    name: "Amphetamine",
                    default: false,
                    recipe: None,
                    note: "A substitute the recipe allows but gives no figure for: keep it to a light stimulant dose, read against the reference range.",
                },
                ComboOption {
                    name: "Dextroamphetamine",
                    default: false,
                    recipe: None,
                    note: "A substitute the recipe allows but gives no figure for: keep it to a light stimulant dose, read against the reference range.",
                },
            ],
        },
        ComboSlot {
            role: "tryptamine",
            label: "Tryptamine",
            options: &[
                ComboOption {
                    name: "5-MeO-MiPT",
                    default: true,
                    recipe: Some(RecipeDose::Flat { mg: 2.0, unit: "mg" }),
                    note: "Dosed flatly in the recipe, not scaled with intensity.",
                },
                ComboOption {
                    name: "4-HO-MET",
                    default: false,
                    recipe: Some(RecipeDose::Flat { mg: 5.0, unit: "mg" }),
                    note: "The alternative tryptamine, also dosed flatly.",
                },
            ],
        },
    ],
};

/// The combination a typed name means, by its name or any alias (case and
/// surrounding space ignored). `None` for anything that isn't a known
/// combination.
pub fn find(typed: &str) -> Option<&'static Combo> {
    let k = typed.trim().to_lowercase();
    if k.is_empty() {
        return None;
    }
    COMBOS.iter().find(|c| {
        c.name.eq_ignore_ascii_case(&k) || c.aliases.iter().any(|a| a.eq_ignore_ascii_case(&k))
    })
}

/// Expand any combination name among `names` into its default parts, keeping
/// every other name as written and dropping duplicates. Returns the parts to
/// check and a note for each combination recognized.
pub fn expand(names: &[String]) -> (Vec<String>, Vec<Warning>) {
    let mut out: Vec<String> = Vec::new();
    let mut notes: Vec<Warning> = Vec::new();
    let push = |n: String, out: &mut Vec<String>| {
        if !out.iter().any(|x| x.eq_ignore_ascii_case(&n)) {
            out.push(n);
        }
    };
    for n in names {
        match find(n) {
            Some(c) => {
                for part in c.default_components() {
                    push(part, &mut out);
                }
                notes.push(c.note());
            }
            None => push(n.clone(), &mut out),
        }
    }
    (out, notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_aliases_resolve() {
        assert_eq!(find("Borax combo").map(|c| c.name), Some("Borax combo"));
        assert_eq!(find("  BORAX  ").map(|c| c.name), Some("Borax combo"));
        assert_eq!(find("blue bliss").map(|c| c.name), Some("Borax combo"));
        assert_eq!(find("pink star").map(|c| c.name), Some("Borax combo"));
        assert!(find("mdma").is_none());
        assert!(find("").is_none());
    }

    #[test]
    fn default_components_are_one_per_slot() {
        let c = find("borax").unwrap();
        assert_eq!(c.default_components(), vec!["5-MAPB", "2-FMA", "5-MeO-MiPT"]);
    }

    #[test]
    fn meth_is_not_an_option() {
        let c = find("borax").unwrap();
        let names: Vec<&str> = c.slots.iter().flat_map(|s| s.options.iter().map(|o| o.name)).collect();
        assert!(!names.iter().any(|n| n.eq_ignore_ascii_case("methamphetamine")));
        // The stimulant slot offers 2-FMA and the two amphetamines, nothing else.
        let stim = c.slots.iter().find(|s| s.role == "stimulant").unwrap();
        assert_eq!(stim.options.len(), 3);
    }

    #[test]
    fn expand_turns_a_combo_into_its_parts_with_a_note() {
        let (parts, notes) = expand(&["borax combo".to_string()]);
        assert_eq!(parts, vec!["5-MAPB", "2-FMA", "5-MeO-MiPT"]);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].severity, "note");
        assert_eq!(notes[0].a, "Borax combo");
        assert!(notes[0].b.is_empty());
    }

    #[test]
    fn expand_leaves_plain_names_alone_and_dedups() {
        let (parts, notes) = expand(&["MDMA".to_string(), "mdma".to_string(), "Ketamine".to_string()]);
        assert_eq!(parts, vec!["MDMA", "Ketamine"]);
        assert!(notes.is_empty());
    }

    #[test]
    fn a_combo_mixed_with_a_plain_name_expands_and_keeps_both() {
        let (parts, notes) = expand(&["borax".to_string(), "alcohol".to_string()]);
        assert_eq!(parts, vec!["5-MAPB", "2-FMA", "5-MeO-MiPT", "alcohol"]);
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn the_recipe_scales_as_written() {
        let r = RecipeDose::Scaled { base: 45.0, span: 30.0, unit: "mg" };
        assert_eq!(r.amount(0.0), 45.0);
        assert_eq!(r.amount(10.0), 75.0);
        assert_eq!(r.amount(5.0), 60.0);
        // Clamped to the scale.
        assert_eq!(r.amount(20.0), 75.0);
        assert_eq!(r.amount(-3.0), 45.0);
        // The stimulant figure.
        let s = RecipeDose::Scaled { base: 15.0, span: 10.0, unit: "mg" };
        assert_eq!(s.amount(0.0), 15.0);
        assert_eq!(s.amount(10.0), 25.0);
        // Flat ignores intensity.
        let f = RecipeDose::Flat { mg: 2.0, unit: "mg" };
        assert_eq!(f.amount(0.0), 2.0);
        assert_eq!(f.amount(10.0), 2.0);
    }
}

#[cfg(test)]
mod reference_tests {
    use super::*;
    use crate::pw;

    /// Every substance a combo names must be in the bundled reference by that
    /// exact spelling, or its interaction data and ranges won't resolve.
    #[test]
    fn every_component_is_in_the_reference() {
        let reference = pw::parse_slim(include_str!("../../resources/dosewiki.json")).unwrap();
        let has = |name: &str| reference.iter().any(|s| s.name.eq_ignore_ascii_case(name));
        for c in COMBOS {
            for slot in c.slots {
                for opt in slot.options {
                    assert!(has(opt.name), "{} not in reference by that spelling", opt.name);
                }
            }
        }
    }
}
